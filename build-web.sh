#!/usr/bin/env sh
# Builds the browser client (OWNER: C4 / HD-2D module BUILD, docs/hd2d/PLAN.md §2.1).
# Two wasm builds, chosen at runtime by web/index.html (WebGPU adapter -> pkg-webgpu, else pkg-webgl2):
#   web/pkg-webgl2/   default crate features (`webgl2`)               -> render tier Compat
#   web/pkg-webgpu/   `--no-default-features --features webgpu`       -> render tier Full (no prepass effects)
# Usage:
#   ./build-web.sh                    both builds, then: cargo run -p ts-server --release   (http://localhost:8000)
#   ./build-web.sh --target webgl2    one build only (also: --target webgpu, --target both)
#   NOOPT=1 ./build-web.sh            skip wasm-opt (faster, bigger); same as --noopt
# Steps per build: cargo (profile wasm-release: opt-level "z" (sim crate 3), fat LTO, 1 CGU) -> wasm-bindgen (must
# match the wasm-bindgen crate version in Cargo.lock) -> wasm-opt (binaryen; downloaded into ~/.cargo/bin when
# missing). Both builds share target/wasm32-unknown-unknown/wasm-release (cargo keys dependency artifacts by feature
# set, so alternating builds reuse both caches; only ts-client and the fat-LTO link are redone).
set -eu
cd "$(dirname "$0")"

TARGET=both
while [ $# -gt 0 ]; do
  case "$1" in
    --target|-t) TARGET="${2:-}"; shift 2 ;;
    --target=*) TARGET="${1#--target=}"; shift ;;
    --noopt) NOOPT=1; shift ;;
    -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
    *) echo "argomento sconosciuto: $1 (uso: --target both|webgl2|webgpu, --noopt)"; exit 2 ;;
  esac
done
case "$TARGET" in
  both) BUILDS="webgl2 webgpu" ;;
  webgl2|webgpu) BUILDS="$TARGET" ;;
  *) echo "--target: atteso both, webgl2 o webgpu (non '$TARGET')"; exit 2 ;;
esac

BINARYEN_VERSION=version_133
WASM="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/wasm-release/ts_client.wasm"

# wasm-bindgen-cli must be exactly the version of the wasm-bindgen crate in Cargo.lock
want=$(awk '/^name = "wasm-bindgen"$/ { getline; gsub(/version = |"/, ""); print; exit }' Cargo.lock)
have=""
if command -v wasm-bindgen >/dev/null 2>&1; then
  have=$(wasm-bindgen --version | awk '{ print $2 }')
fi
if [ -n "$want" ] && [ "$have" != "$want" ]; then
  echo "installo wasm-bindgen-cli $want (trovato: ${have:-nessuno})"
  cargo install wasm-bindgen-cli --version "$want" --locked
fi

# wasm-opt: on PATH, or downloaded once into ~/.cargo/bin
OPT=""
find_opt() {
  if command -v wasm-opt >/dev/null 2>&1; then OPT=wasm-opt; return; fi
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) plat=x86_64-linux ;;
    Linux-aarch64) plat=aarch64-linux ;;
    Darwin-arm64) plat=arm64-macos ;;
    Darwin-x86_64) plat=x86_64-macos ;;
    MINGW*-x86_64 | MSYS*-x86_64 | CYGWIN*-x86_64) plat=x86_64-windows ;;
    *) plat="" ;;
  esac
  [ -n "$plat" ] || return 0
  dest="$HOME/.cargo/bin"
  tmp=$(mktemp -d)
  url="https://github.com/WebAssembly/binaryen/releases/download/$BINARYEN_VERSION/binaryen-$BINARYEN_VERSION-$plat.tar.gz"
  echo "wasm-opt non trovato: scarico binaryen $BINARYEN_VERSION in $dest"
  if curl -fsSL "$url" -o "$tmp/b.tar.gz" && tar -xzf "$tmp/b.tar.gz" -C "$tmp"; then
    mkdir -p "$dest"
    # the macOS / Linux archives link libbinaryen from ../lib: keep the layout next to the binary
    if [ -d "$tmp/binaryen-$BINARYEN_VERSION/lib" ]; then
      mkdir -p "$HOME/.cargo/lib"
      cp -R "$tmp/binaryen-$BINARYEN_VERSION/lib/." "$HOME/.cargo/lib/" 2>/dev/null || true
    fi
    for f in "$tmp/binaryen-$BINARYEN_VERSION/bin/wasm-opt" "$tmp/binaryen-$BINARYEN_VERSION/bin/wasm-opt.exe"; do
      if [ -f "$f" ]; then cp "$f" "$dest/"; fi
    done
    if [ -x "$dest/wasm-opt" ]; then OPT="$dest/wasm-opt"; fi
    if [ -x "$dest/wasm-opt.exe" ]; then OPT="$dest/wasm-opt.exe"; fi
  else
    echo "download di wasm-opt fallito: salto l'ottimizzazione"
  fi
  rm -rf "$tmp"
}
if [ -z "${NOOPT:-}" ]; then find_opt; fi

size() { wc -c < "$1" | tr -d ' '; }
mb() { awk -v b="$1" 'BEGIN { printf "%.1f MB", b / 1048576 }'; }
SUMMARY=""

for b in $BUILDS; do
  out="web/pkg-$b"
  echo "== build $b -> $out"
  if [ "$b" = webgpu ]; then
    cargo build -p ts-client --lib --profile wasm-release --target wasm32-unknown-unknown --no-default-features --features webgpu
  else
    cargo build -p ts-client --lib --profile wasm-release --target wasm32-unknown-unknown
  fi
  rm -rf "$out"
  wasm-bindgen --target web --no-typescript --out-dir "$out" --out-name ts_client "$WASM"
  bg="$out/ts_client_bg.wasm"
  before=$(size "$bg")
  if [ -z "${NOOPT:-}" ]; then
    if [ -n "$OPT" ]; then
      # features used by rustc's default wasm32 target. -Oz: about 10 % smaller than -O3 (25 vs 28 MB); the browser
      # JIT inlines small hot functions anyway, and the sim crate is compiled at opt-level 3 by cargo
      "$OPT" -Oz --strip-debug --strip-producers \
        --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals \
        --enable-reference-types --enable-multivalue \
        -o "$bg" "$bg"
    else
      echo "wasm-opt non disponibile: salto l'ottimizzazione"
    fi
  fi
  after=$(size "$bg")
  gz=""
  if command -v gzip >/dev/null 2>&1; then gz=", gzip -9 $(mb "$(gzip -9 -c "$bg" | wc -c | tr -d ' ')")"; fi
  line="$b: ts_client_bg.wasm $(mb "$after") ($after byte; prima di wasm-opt $(mb "$before")$gz)"
  echo "$line"
  SUMMARY="$SUMMARY$line
"
done

# the single-build output of the pre-HD-2D loader
rm -rf web/pkg
echo "== dimensioni"
printf "%s" "$SUMMARY"
