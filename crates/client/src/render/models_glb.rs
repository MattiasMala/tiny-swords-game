// OWNER: HD-2D module MODELS — minimal GLB reader for the user's Blender library (docs/hd2d/PLAN.md §4.3, D-K).
//
// The library's GLBs are uniform (research-client §1): one `body` mesh node, optional `part_<name>` nodes (animated
// pivots) and `FX_<name>` empties with extras, translation-only nodes, triangle lists with `u16` indices and tightly
// packed `f32` POSITION / NORMAL / TEXCOORD_0, one material per primitive with an embedded PNG base colour texture,
// `emissiveFactor` on the glow materials. Anything outside this subset is an error: the kind then falls back to its
// sprite (fail-soft, §4.1). No `bevy_gltf`: the bake needs the raw data anyway and it saves wasm size.
//
// * `GlbBytes` + `GlbBytesLoader` (extension `glb`): the raw file as an asset (native from disk, web over HTTP).
// * `parse(bytes, decode_images)` → `GlbFile` (nodes with merged primitives, materials, RGBA8 images).

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, RenderAssetUsages};
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use serde::Deserialize;

/// A `.glb` file's bytes.
#[derive(Asset, TypePath, Debug)]
pub struct GlbBytes(pub Vec<u8>);

/// Loads any `.glb` as raw bytes (parsed later by the bake, spread over frames).
#[derive(Default, TypePath)]
pub struct GlbBytesLoader;

impl AssetLoader for GlbBytesLoader {
    type Asset = GlbBytes;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _ctx: &mut LoadContext<'_>,
    ) -> Result<GlbBytes, std::io::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(GlbBytes(bytes))
    }

    fn extensions(&self) -> &[&str] {
        &["glb"]
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Parsed data
// ---------------------------------------------------------------------------------------------------------------

/// One triangle-list primitive.
#[derive(Clone, Debug, Default)]
pub struct GlbPrim {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub idx: Vec<u16>,
    /// index into `GlbFile::materials`
    pub material: usize,
}

/// One node (mesh nodes carry primitives, `FX_*` empties carry extras).
#[derive(Clone, Debug, Default)]
pub struct GlbNode {
    pub name: String,
    pub translation: Vec3,
    pub prims: Vec<GlbPrim>,
    /// the node's glTF `extras` (FX sockets)
    pub extras: Option<serde_json::Value>,
}

#[derive(Clone, Debug)]
pub struct GlbMaterial {
    pub name: String,
    /// index into `GlbFile::images`
    pub image: usize,
    /// `emissiveFactor` > 0 (PaletteGlow, T_mint_glow)
    pub emissive: bool,
}

/// Decoded RGBA8 (sRGB) image, row 0 = top.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlbImage {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct GlbFile {
    pub nodes: Vec<GlbNode>,
    pub materials: Vec<GlbMaterial>,
    /// empty when parsed without `decode_images`
    pub images: Vec<GlbImage>,
}

impl GlbFile {
    pub fn node(&self, name: &str) -> Option<&GlbNode> {
        self.nodes.iter().find(|n| n.name == name)
    }

    /// Triangles of every mesh node (`body` + parts).
    pub fn triangles(&self) -> usize {
        self.nodes
            .iter()
            .flat_map(|n| n.prims.iter())
            .map(|p| p.idx.len() / 3)
            .sum()
    }
}

// ---------------------------------------------------------------------------------------------------------------
// JSON subset
// ---------------------------------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct JRoot {
    #[serde(default)]
    nodes: Vec<JNode>,
    #[serde(default)]
    meshes: Vec<JMesh>,
    #[serde(default)]
    materials: Vec<JMaterial>,
    #[serde(default)]
    textures: Vec<JTexture>,
    #[serde(default)]
    images: Vec<JImage>,
    #[serde(default)]
    accessors: Vec<JAccessor>,
    #[serde(default, rename = "bufferViews")]
    buffer_views: Vec<JView>,
    #[serde(default, rename = "extensionsRequired")]
    extensions_required: Vec<String>,
}

#[derive(Deserialize)]
struct JNode {
    #[serde(default)]
    name: String,
    mesh: Option<usize>,
    translation: Option<[f32; 3]>,
    rotation: Option<[f32; 4]>,
    scale: Option<[f32; 3]>,
    matrix: Option<Vec<f32>>,
    #[serde(default)]
    children: Vec<usize>,
    extras: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct JMesh {
    primitives: Vec<JPrim>,
}

#[derive(Deserialize)]
struct JPrim {
    attributes: JAttrs,
    indices: Option<usize>,
    material: Option<usize>,
    mode: Option<u32>,
    #[serde(default)]
    targets: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct JAttrs {
    #[serde(rename = "POSITION")]
    position: Option<usize>,
    #[serde(rename = "NORMAL")]
    normal: Option<usize>,
    #[serde(rename = "TEXCOORD_0")]
    texcoord0: Option<usize>,
}

#[derive(Deserialize)]
struct JMaterial {
    #[serde(default)]
    name: String,
    #[serde(rename = "pbrMetallicRoughness")]
    pbr: Option<JPbr>,
    #[serde(rename = "emissiveFactor")]
    emissive_factor: Option<[f32; 3]>,
}

#[derive(Deserialize)]
struct JPbr {
    #[serde(rename = "baseColorTexture")]
    base_color_texture: Option<JTexRef>,
}

#[derive(Deserialize)]
struct JTexRef {
    index: usize,
}

#[derive(Deserialize)]
struct JTexture {
    source: Option<usize>,
}

#[derive(Deserialize)]
struct JImage {
    #[serde(rename = "bufferView")]
    buffer_view: Option<usize>,
    #[serde(rename = "mimeType")]
    mime_type: Option<String>,
}

#[derive(Deserialize)]
struct JAccessor {
    #[serde(rename = "bufferView")]
    buffer_view: Option<usize>,
    #[serde(default, rename = "byteOffset")]
    byte_offset: usize,
    #[serde(rename = "componentType")]
    component_type: u32,
    count: usize,
    #[serde(rename = "type")]
    ty: String,
    #[serde(default)]
    normalized: bool,
    sparse: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct JView {
    #[serde(default)]
    buffer: usize,
    #[serde(default, rename = "byteOffset")]
    byte_offset: usize,
    #[serde(rename = "byteLength")]
    byte_length: usize,
    #[serde(rename = "byteStride")]
    byte_stride: Option<usize>,
}

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;
const F32: u32 = 5126;
const U16: u32 = 5123;

fn u32_at(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| "file troncato".to_string())
}

/// Bytes of a buffer view (only buffer 0 = the BIN chunk exists in a GLB).
fn view_bytes<'a>(j: &JRoot, bin: &'a [u8], v: usize) -> Result<&'a [u8], String> {
    let view = j.buffer_views.get(v).ok_or("bufferView mancante")?;
    if view.buffer != 0 {
        return Err("buffer esterno non supportato".into());
    }
    bin.get(view.byte_offset..view.byte_offset.saturating_add(view.byte_length))
        .ok_or_else(|| "bufferView fuori dal BIN".into())
}

/// Reads a tightly packed accessor of `comps` components of `ctype` → raw little-endian bytes.
fn accessor_bytes<'a>(j: &JRoot, bin: &'a [u8], a: usize, ctype: u32, ty: &str, comps: usize) -> Result<(&'a [u8], usize), String> {
    let acc = j.accessors.get(a).ok_or("accessor mancante")?;
    if acc.sparse.is_some() || acc.normalized {
        return Err("accessor sparse/normalizzato".into());
    }
    if acc.component_type != ctype || acc.ty != ty {
        return Err(format!("accessor {}/{} invece di {ctype}/{ty}", acc.component_type, acc.ty));
    }
    let size = if ctype == U16 { 2 } else { 4 } * comps;
    let vi = acc.buffer_view.ok_or("accessor senza bufferView")?;
    let view = j.buffer_views.get(vi).ok_or("bufferView mancante")?;
    if let Some(s) = view.byte_stride
        && s != size
    {
        return Err("accessor con stride".into());
    }
    let vb = view_bytes(j, bin, vi)?;
    let len = acc.count.checked_mul(size).ok_or("accessor troppo grande")?;
    let b = vb
        .get(acc.byte_offset..acc.byte_offset.saturating_add(len))
        .ok_or("accessor fuori dalla bufferView")?;
    Ok((b, acc.count))
}

fn read_f32s<const N: usize>(j: &JRoot, bin: &[u8], a: usize, ty: &str) -> Result<Vec<[f32; N]>, String> {
    let (b, n) = accessor_bytes(j, bin, a, F32, ty, N)?;
    let mut out = Vec::with_capacity(n);
    for c in b.chunks_exact(4 * N) {
        let mut v = [0f32; N];
        for (k, x) in v.iter_mut().enumerate() {
            let f = f32::from_le_bytes([c[4 * k], c[4 * k + 1], c[4 * k + 2], c[4 * k + 3]]);
            if !f.is_finite() {
                return Err("valore non finito".into());
            }
            *x = f;
        }
        out.push(v);
    }
    Ok(out)
}

/// Decodes an embedded PNG to RGBA8 (row 0 = top).
pub fn decode_png(bytes: &[u8]) -> Result<GlbImage, String> {
    let img = Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::MAIN_WORLD,
    )
    .map_err(|e| format!("png: {e}"))?;
    let (w, h) = (img.width(), img.height());
    let data = img.data.as_deref().ok_or("png senza dati")?;
    let n = w as usize * h as usize;
    let rgba = match img.texture_descriptor.format {
        TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm if data.len() >= n * 4 => data[..n * 4].to_vec(),
        // 16-bit PNGs: keep the high byte of each little-endian channel
        TextureFormat::Rgba16Unorm if data.len() >= n * 8 => data[..n * 8].chunks_exact(2).map(|c| c[1]).collect(),
        TextureFormat::R8Unorm if data.len() >= n => data[..n].iter().flat_map(|&v| [v, v, v, 255]).collect(),
        TextureFormat::Rg8Unorm if data.len() >= n * 2 => {
            data[..n * 2].chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect()
        }
        f => return Err(format!("formato png non supportato {f:?}")),
    };
    Ok(GlbImage { w, h, rgba })
}

/// Parses a GLB of the library subset. `decode_images = false` skips the PNG decode (geometry only).
pub fn parse(bytes: &[u8], decode_images: bool) -> Result<GlbFile, String> {
    if u32_at(bytes, 0)? != GLB_MAGIC {
        return Err("non è un file GLB".into());
    }
    if u32_at(bytes, 4)? != 2 {
        return Err("versione GLB non supportata".into());
    }
    let total = (u32_at(bytes, 8)? as usize).min(bytes.len());
    // chunks
    let (mut json, mut bin): (Option<&[u8]>, Option<&[u8]>) = (None, None);
    let mut at = 12usize;
    while at + 8 <= total {
        let len = u32_at(bytes, at)? as usize;
        let ty = u32_at(bytes, at + 4)?;
        // checked: a corrupt length must not overflow `usize` on wasm32
        let end = (at + 8).checked_add(len).ok_or("chunk troncato")?;
        let data = bytes.get(at + 8..end).ok_or("chunk troncato")?;
        match ty {
            CHUNK_JSON if json.is_none() => json = Some(data),
            CHUNK_BIN if bin.is_none() => bin = Some(data),
            _ => {}
        }
        at += 8 + len.div_ceil(4) * 4;
    }
    let json = json.ok_or("chunk JSON mancante")?;
    let bin = bin.unwrap_or(&[]);
    let j: JRoot = serde_json::from_slice(json).map_err(|e| format!("json: {e}"))?;
    if !j.extensions_required.is_empty() {
        return Err(format!("estensioni richieste: {:?}", j.extensions_required));
    }
    // materials → images
    let mut materials = Vec::with_capacity(j.materials.len());
    for m in &j.materials {
        let tex = m
            .pbr
            .as_ref()
            .and_then(|p| p.base_color_texture.as_ref())
            .ok_or_else(|| format!("materiale {} senza texture", m.name))?;
        let image = j
            .textures
            .get(tex.index)
            .and_then(|t| t.source)
            .ok_or("texture senza immagine")?;
        if image >= j.images.len() {
            return Err("immagine mancante".into());
        }
        materials.push(GlbMaterial {
            name: m.name.clone(),
            image,
            emissive: m.emissive_factor.is_some_and(|e| e.iter().any(|&v| v > 0.0)),
        });
    }
    let mut images = Vec::new();
    if decode_images {
        images.reserve(j.images.len());
        for im in &j.images {
            if im.mime_type.as_deref().is_some_and(|m| m != "image/png") {
                return Err("immagine non png".into());
            }
            let v = im.buffer_view.ok_or("immagine esterna non supportata")?;
            images.push(decode_png(view_bytes(&j, bin, v)?)?);
        }
    }
    // nodes
    let mut nodes = Vec::with_capacity(j.nodes.len());
    for n in &j.nodes {
        if !n.children.is_empty() || n.matrix.is_some() {
            return Err(format!("nodo {} con figli/matrice", n.name));
        }
        if n.rotation.is_some_and(|r| r != [0.0, 0.0, 0.0, 1.0]) || n.scale.is_some_and(|s| s != [1.0, 1.0, 1.0]) {
            return Err(format!("nodo {} ruotato/scalato", n.name));
        }
        let mut node = GlbNode {
            name: n.name.clone(),
            translation: n.translation.map(Vec3::from_array).unwrap_or(Vec3::ZERO),
            prims: Vec::new(),
            extras: n.extras.clone(),
        };
        if let Some(mi) = n.mesh {
            let mesh = j.meshes.get(mi).ok_or("mesh mancante")?;
            for p in &mesh.primitives {
                if p.mode.is_some_and(|m| m != 4) || !p.targets.is_empty() {
                    return Err("primitiva non triangolare / morph".into());
                }
                let pos = read_f32s::<3>(&j, bin, p.attributes.position.ok_or("POSITION mancante")?, "VEC3")?;
                let nrm = read_f32s::<3>(&j, bin, p.attributes.normal.ok_or("NORMAL mancante")?, "VEC3")?;
                let uv = read_f32s::<2>(&j, bin, p.attributes.texcoord0.ok_or("TEXCOORD_0 mancante")?, "VEC2")?;
                if nrm.len() != pos.len() || uv.len() != pos.len() {
                    return Err("attributi di lunghezza diversa".into());
                }
                let (ib, _) = accessor_bytes(&j, bin, p.indices.ok_or("indici mancanti")?, U16, "SCALAR", 1)?;
                let idx: Vec<u16> = ib.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                if idx.len() % 3 != 0 || idx.iter().any(|&i| i as usize >= pos.len()) {
                    return Err("indici non validi".into());
                }
                let material = p.material.ok_or("primitiva senza materiale")?;
                if material >= materials.len() {
                    return Err("materiale mancante".into());
                }
                node.prims.push(GlbPrim {
                    pos,
                    nrm,
                    uv,
                    idx,
                    material,
                });
            }
        }
        nodes.push(node);
    }
    if !nodes.iter().any(|n| n.name == "body" && !n.prims.is_empty()) {
        return Err("nodo body mancante".into());
    }
    Ok(GlbFile {
        nodes,
        materials,
        images,
    })
}

/// FX socket extras (`{"tsw_fx": "fire", "frames": 8, "fps": 10, "height_m": 0.9, ...}`).
#[derive(Clone, Debug, PartialEq)]
pub struct SocketExtras {
    pub kind: String,
    pub frames: u8,
    pub fps: f32,
    pub height_m: f32,
}

impl GlbNode {
    /// The FX socket data of an `FX_*` empty.
    pub fn socket(&self) -> Option<SocketExtras> {
        if !self.name.starts_with("FX_") {
            return None;
        }
        let e = self.extras.as_ref()?;
        Some(SocketExtras {
            kind: e.get("tsw_fx")?.as_str()?.to_string(),
            frames: e.get("frames").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 64) as u8,
            fps: e.get("fps").and_then(|v| v.as_f64()).unwrap_or(8.0).clamp(0.5, 60.0) as f32,
            height_m: e.get("height_m").and_then(|v| v.as_f64()).unwrap_or(0.5).clamp(0.01, 10.0) as f32,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn models_dir() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Models")
    }

    pub fn read(rel: &str) -> Option<Vec<u8>> {
        std::fs::read(models_dir().join(rel)).ok()
    }

    #[test]
    fn rejects_garbage_without_panicking() {
        assert!(parse(&[], true).is_err());
        assert!(parse(b"glTF\x02\0\0\0\x0c\0\0\0", true).is_err());
        let mut b = b"glTF\x02\0\0\0\xff\0\0\0\x10\0\0\0JSON".to_vec();
        b.extend_from_slice(b"{\"nodes\":[1]}");
        assert!(parse(&b, true).is_err());
        // truncated real file
        if let Some(f) = read("Props/barrel/barrel.glb") {
            for cut in [20, 100, f.len() / 2, f.len() - 3] {
                assert!(parse(&f[..cut], true).is_err(), "cut {cut}");
            }
        }
    }

    #[test]
    fn parses_smith_with_sockets() {
        let Some(b) = read("ExtraBuildings/Smith/Smith_Blue.glb") else {
            return;
        };
        let g = parse(&b, true).expect("parse");
        assert_eq!(g.triangles(), 7756);
        let fire = g.node("FX_fire").and_then(|n| n.socket()).expect("fire socket");
        assert_eq!(fire.kind, "fire");
        assert_eq!(fire.frames, 8);
        assert!((fire.height_m - 0.7).abs() < 1e-4);
        assert!(g.node("FX_smoke").is_some());
        assert!(g.images.iter().all(|i| i.rgba.len() == (i.w * i.h * 4) as usize));
    }
}
