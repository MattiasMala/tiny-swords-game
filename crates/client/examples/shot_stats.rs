// OWNER: HD-2D module BUILD — screenshot metrics for the HD-2D acceptance criteria (docs/hd2d/PLAN.md §6.1 B7, §9.2).
//
//   cargo run -p ts-client --example shot_stats -- A.png [B.png]
//
// Prints one JSON object:
// * `a` (and `b`): `size`, `mean_luma` (0–255, Rec.709 weights on the sRGB values), `centre_luma` (middle 20 % × 20 %),
//   `corner_luma` (mean of four 8 % × 8 % corner boxes), `corner_centre` (ratio), `centre_saturation` (mean HSV
//   saturation of the centre box, 0–1), `sharpness` (10 horizontal strips, top to bottom: variance of the 4-neighbour
//   Laplacian of luma divided by the strip's mean luma²);
// * with B: `sharpness_ratio` = per-strip `a.sharpness / b.sharpness` (e.g. V01 / V18 for the DoF criteria C2, C4).
// Exit code 1 (and `{"error": ...}`) when a file cannot be read.

use std::fs::File;
use std::io::BufReader;

const STRIPS: usize = 10;

/// Luma image (sRGB values, 0–255) plus the RGB needed for saturation.
struct Shot {
    w: usize,
    h: usize,
    luma: Vec<f32>,
    rgb: Vec<[f32; 3]>,
}

fn load(path: &str) -> Result<Shot, String> {
    let file = File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut dec = png::Decoder::new(BufReader::new(file));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().map_err(|e| format!("{path}: {e}"))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("{path}: immagine troppo grande"))?;
    let mut buf = vec![0u8; size];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("{path}: {e}"))?;
    let (w, h) = (info.width as usize, info.height as usize);
    if w < 8 || h < 8 {
        return Err(format!("{path}: immagine troppo piccola ({w}x{h})"));
    }
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err(format!("{path}: palette non espansa")),
    };
    let mut luma = Vec::with_capacity(w * h);
    let mut rgb = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = &buf[y * info.line_size..];
        for x in 0..w {
            let p = &row[x * channels..];
            let c = if channels >= 3 {
                [p[0] as f32, p[1] as f32, p[2] as f32]
            } else {
                [p[0] as f32; 3]
            };
            luma.push(0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]);
            rgb.push(c);
        }
    }
    Ok(Shot { w, h, luma, rgb })
}

/// Pixel box `[x0, x1) × [y0, y1)` from fractions of the frame.
fn frac_box(s: &Shot, fx0: f32, fy0: f32, fw: f32, fh: f32) -> (usize, usize, usize, usize) {
    let x0 = ((fx0 * s.w as f32) as usize).min(s.w - 1);
    let y0 = ((fy0 * s.h as f32) as usize).min(s.h - 1);
    let x1 = (((fx0 + fw) * s.w as f32) as usize).clamp(x0 + 1, s.w);
    let y1 = (((fy0 + fh) * s.h as f32) as usize).clamp(y0 + 1, s.h);
    (x0, y0, x1, y1)
}

fn box_mean(s: &Shot, b: (usize, usize, usize, usize), f: impl Fn(usize) -> f32) -> f32 {
    let (x0, y0, x1, y1) = b;
    let mut sum = 0.0f64;
    for y in y0..y1 {
        for x in x0..x1 {
            sum += f(y * s.w + x) as f64;
        }
    }
    (sum / ((x1 - x0) * (y1 - y0)) as f64) as f32
}

fn saturation(c: [f32; 3]) -> f32 {
    let max = c[0].max(c[1]).max(c[2]);
    let min = c[0].min(c[1]).min(c[2]);
    if max <= 0.0 { 0.0 } else { (max - min) / max }
}

/// Variance of the 4-neighbour Laplacian of luma / mean luma², per horizontal strip (interior pixels only).
fn sharpness(s: &Shot) -> Vec<f32> {
    (0..STRIPS)
        .map(|i| {
            let y0 = (i * s.h / STRIPS).max(1);
            let y1 = ((i + 1) * s.h / STRIPS).min(s.h - 1);
            let (mut n, mut sum, mut sum2, mut lsum) = (0f64, 0f64, 0f64, 0f64);
            for y in y0..y1 {
                for x in 1..s.w - 1 {
                    let c = y * s.w + x;
                    let l = s.luma[c - 1] + s.luma[c + 1] + s.luma[c - s.w] + s.luma[c + s.w] - 4.0 * s.luma[c];
                    n += 1.0;
                    sum += l as f64;
                    sum2 += (l as f64) * (l as f64);
                    lsum += s.luma[c] as f64;
                }
            }
            if n == 0.0 {
                return 0.0;
            }
            let mean = sum / n;
            let var = (sum2 / n - mean * mean).max(0.0);
            let ml = lsum / n;
            if ml <= 1e-3 { 0.0 } else { (var / (ml * ml)) as f32 }
        })
        .collect()
}

fn round(v: f32, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (v as f64 * k).round() / k
}

fn metrics(s: &Shot) -> (serde_json::Value, Vec<f32>) {
    let mean = box_mean(s, (0, 0, s.w, s.h), |i| s.luma[i]);
    let centre_box = frac_box(s, 0.4, 0.4, 0.2, 0.2);
    let centre = box_mean(s, centre_box, |i| s.luma[i]);
    let corners = [(0.0, 0.0), (0.92, 0.0), (0.0, 0.92), (0.92, 0.92)]
        .map(|(x, y)| box_mean(s, frac_box(s, x, y, 0.08, 0.08), |i| s.luma[i]));
    let corner = corners.iter().sum::<f32>() / 4.0;
    let sat = box_mean(s, centre_box, |i| saturation(s.rgb[i]));
    let sharp = sharpness(s);
    let v = serde_json::json!({
        "size": [s.w, s.h],
        "mean_luma": round(mean, 2),
        "centre_luma": round(centre, 2),
        "corner_luma": round(corner, 2),
        "corner_lumas": corners.map(|c| round(c, 2)),
        "corner_centre": if centre > 0.0 { round(corner / centre, 3) } else { 0.0 },
        "centre_saturation": round(sat, 3),
        "sharpness": sharp.iter().map(|&x| round(x, 4)).collect::<Vec<_>>(),
    });
    (v, sharp)
}

fn run(args: &[String]) -> Result<serde_json::Value, String> {
    let Some(a) = args.first() else {
        return Err("uso: shot_stats A.png [B.png]".into());
    };
    let shot_a = load(a)?;
    let (ma, sa) = metrics(&shot_a);
    let mut out = serde_json::json!({ "a": ma, "a_path": a });
    if let Some(b) = args.get(1) {
        let shot_b = load(b)?;
        if (shot_a.w, shot_a.h) != (shot_b.w, shot_b.h) {
            eprintln!(
                "attenzione: dimensioni diverse ({}x{} e {}x{})",
                shot_a.w, shot_a.h, shot_b.w, shot_b.h
            );
        }
        let (mb, sb) = metrics(&shot_b);
        let ratio: Vec<f64> = sa
            .iter()
            .zip(&sb)
            .map(|(x, y)| if *y > 0.0 { round(x / y, 3) } else { 0.0 })
            .collect();
        out["b"] = mb;
        out["b_path"] = serde_json::json!(b);
        out["sharpness_ratio"] = serde_json::json!(ratio);
    }
    Ok(out)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(v) => println!("{v}"),
        Err(e) => {
            println!("{}", serde_json::json!({ "error": e }));
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(w: usize, h: usize, f: impl Fn(usize, usize) -> f32) -> Shot {
        let mut luma = Vec::new();
        let mut rgb = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let v = f(x, y);
                luma.push(v);
                rgb.push([v; 3]);
            }
        }
        Shot { w, h, luma, rgb }
    }

    #[test]
    fn flat_and_checker() {
        let flat = shot(100, 100, |_, _| 100.0);
        assert!(sharpness(&flat).iter().all(|&s| s == 0.0));
        let (m, _) = metrics(&flat);
        assert_eq!(m["mean_luma"], 100.0);
        assert_eq!(m["corner_centre"], 1.0);
        let checker = shot(100, 100, |x, y| if (x + y) % 2 == 0 { 50.0 } else { 150.0 });
        assert!(sharpness(&checker).iter().all(|&s| s > 1.0));
    }
}
