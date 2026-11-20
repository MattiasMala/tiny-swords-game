# Builds the browser client (OWNER: C4 / HD-2D module BUILD, docs/hd2d/PLAN.md §2.1).
# Two wasm builds, chosen at runtime by web/index.html (WebGPU adapter -> pkg-webgpu, else pkg-webgl2):
#   web/pkg-webgl2/   default crate features (`webgl2`)               -> render tier Compat
#   web/pkg-webgpu/   `--no-default-features --features webgpu`       -> render tier Full (no prepass effects)
# Usage:
#   .\build-web.ps1                     both builds, then: cargo run -p ts-server --release   (http://localhost:8000)
#   .\build-web.ps1 -Target webgl2      one build only (also: -Target webgpu, -Target both)
#   .\build-web.ps1 -NoOpt              skip wasm-opt (faster, bigger)
# Steps per build: cargo (profile wasm-release: opt-level "z" (sim crate 3), fat LTO, 1 CGU) -> wasm-bindgen (must
# match the wasm-bindgen crate version in Cargo.lock) -> wasm-opt (binaryen; downloaded into ~/.cargo/bin when
# missing). Both builds share target/wasm32-unknown-unknown/wasm-release (cargo keys dependency artifacts by feature
# set, so alternating builds reuse both caches; only ts-client and the fat-LTO link are redone).
param(
  [ValidateSet('both', 'webgl2', 'webgpu')][string]$Target = 'both',
  [switch]$NoOpt
)
# 'Continue': cargo / wasm-bindgen write progress to stderr, which Windows PowerShell 5.1 turns into terminating
# error records when the output is redirected; failures are detected through $LASTEXITCODE instead.
$ErrorActionPreference = 'Continue'
Set-Location $PSScriptRoot

$BinaryenVersion = 'version_133'
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$Wasm = Join-Path $TargetDir 'wasm32-unknown-unknown/wasm-release/ts_client.wasm'
$Builds = if ($Target -eq 'both') { @('webgl2', 'webgpu') } else { @($Target) }

# wasm-bindgen-cli must be exactly the version of the wasm-bindgen crate in Cargo.lock
$lock = Get-Content Cargo.lock -Raw
$m = [regex]::Match($lock, 'name = "wasm-bindgen"\r?\nversion = "([^"]+)"')
$want = if ($m.Success) { $m.Groups[1].Value } else { $null }
$have = $null
if (Get-Command wasm-bindgen -ErrorAction SilentlyContinue) {
  $have = ((wasm-bindgen --version) -split ' ')[1]
}
if ($want -and $have -ne $want) {
  Write-Host "installo wasm-bindgen-cli $want (trovato: $have)"
  cargo install wasm-bindgen-cli --version $want --locked
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

# wasm-opt: on PATH, or downloaded once into ~/.cargo/bin
$opt = $null
if (-not $NoOpt) {
  $opt = Get-Command wasm-opt -ErrorAction SilentlyContinue
  if (-not $opt) {
    $dest = Join-Path $env:USERPROFILE '.cargo\bin'
    $url = "https://github.com/WebAssembly/binaryen/releases/download/$BinaryenVersion/binaryen-$BinaryenVersion-x86_64-windows.tar.gz"
    Write-Host "wasm-opt non trovato: scarico binaryen $BinaryenVersion in $dest"
    try {
      $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("binaryen-" + [guid]::NewGuid())
      New-Item -ItemType Directory -Force $tmp -ErrorAction Stop | Out-Null
      $tgz = Join-Path $tmp 'b.tar.gz'
      Invoke-WebRequest -Uri $url -OutFile $tgz -UseBasicParsing -ErrorAction Stop
      tar -xzf $tgz -C $tmp
      if ($LASTEXITCODE -ne 0) { throw "tar: codice $LASTEXITCODE" }
      New-Item -ItemType Directory -Force $dest -ErrorAction Stop | Out-Null
      Copy-Item (Join-Path $tmp "binaryen-$BinaryenVersion\bin\wasm-opt.exe") $dest -Force -ErrorAction Stop
      Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
      $opt = Get-Command wasm-opt -ErrorAction SilentlyContinue
      if (-not $opt) { $opt = Get-Command (Join-Path $dest 'wasm-opt.exe') -ErrorAction Stop }
    } catch {
      Write-Host "download di wasm-opt fallito ($_): salto l'ottimizzazione"
      $opt = $null
    }
  }
}

# gzip -9 size (what the server's CompressionLayer sends, roughly; brotli is ~15 % smaller)
function Get-GzipSize([string]$path) {
  $bytes = [System.IO.File]::ReadAllBytes((Resolve-Path $path))
  $ms = New-Object System.IO.MemoryStream
  $gz = New-Object System.IO.Compression.GZipStream($ms, [System.IO.Compression.CompressionLevel]::Optimal)
  $gz.Write($bytes, 0, $bytes.Length)
  $gz.Close()
  return $ms.ToArray().Length
}

$summary = @()
foreach ($b in $Builds) {
  $out = "web/pkg-$b"
  Write-Host "== build $b -> $out"
  if ($b -eq 'webgpu') {
    cargo build -p ts-client --lib --profile wasm-release --target wasm32-unknown-unknown --no-default-features --features webgpu
  } else {
    cargo build -p ts-client --lib --profile wasm-release --target wasm32-unknown-unknown
  }
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

  if (Test-Path $out) { Remove-Item -Recurse -Force $out }
  wasm-bindgen --target web --no-typescript --out-dir $out --out-name ts_client $Wasm
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

  $bg = Join-Path $out 'ts_client_bg.wasm'
  $before = (Get-Item $bg).Length
  if ($opt) {
    # features used by rustc's default wasm32 target. -Oz: about 10 % smaller than -O3 (25 vs 28 MB); the browser JIT
    # inlines small hot functions anyway, and the sim crate is compiled at opt-level 3 by cargo
    & $opt.Source -Oz --strip-debug --strip-producers `
      --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals `
      --enable-reference-types --enable-multivalue `
      -o $bg $bg
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  } elseif (-not $NoOpt) {
    Write-Host "wasm-opt non disponibile: salto l'ottimizzazione"
  }
  $after = (Get-Item $bg).Length
  $gzs = Get-GzipSize $bg
  $line = "{0}: ts_client_bg.wasm {1:N1} MB ({2} byte; prima di wasm-opt {3:N1} MB, gzip {4:N1} MB)" -f `
    $b, ($after / 1MB), $after, ($before / 1MB), ($gzs / 1MB)
  Write-Host $line
  $summary += $line
}

# the single-build output of the pre-HD-2D loader
if (Test-Path 'web/pkg') { Remove-Item -Recurse -Force 'web/pkg' }
Write-Host '== dimensioni'
$summary | ForEach-Object { Write-Host $_ }
