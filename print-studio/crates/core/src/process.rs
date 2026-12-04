//! Image pipeline: crop → rotate → fit to 384 dots → adjust → dither.
use crate::{load::to_luma, Bitmap};
use image::{imageops, DynamicImage, GrayImage};
use ps_api::{Detected, Dither, Fit, JobOptions, PRINT_WIDTH};

pub const MAX_ROWS: u32 = 16_000; // 2 m of paper

pub fn process(img: &DynamicImage, o: &JobOptions, detected: Detected) -> anyhow::Result<(Bitmap, Vec<String>)> {
    let mut warnings = Vec::new();
    let mut g = to_luma(img);
    // 1. crop (explicit, or auto-trim for documents)
    let crop = o.crop.or_else(|| if o.auto_trim && detected == Detected::Document { crate::load::content_bounds(&g) } else { None });
    if let Some(r) = crop {
        let x = r.x.min(g.width() - 1);
        let y = r.y.min(g.height() - 1);
        let w = r.w.clamp(1, g.width() - x);
        let h = r.h.clamp(1, g.height() - y);
        g = imageops::crop_imm(&g, x, y, w, h).to_image();
    }
    // 2. rotate / flip
    g = match o.rotate % 360 { 90 => imageops::rotate90(&g), 180 => imageops::rotate180(&g), 270 => imageops::rotate270(&g), _ => g };
    if o.flip { g = imageops::flip_horizontal(&g); }
    // 3. fit
    let (sw, sh) = g.dimensions();
    let tw = match o.fit {
        Fit::Width => PRINT_WIDTH,
        Fit::Original => sw.min(PRINT_WIDTH),
        Fit::Custom => o.width_dots.unwrap_or(PRINT_WIDTH).clamp(8, PRINT_WIDTH),
    };
    if o.fit == Fit::Original && sw > PRINT_WIDTH { warnings.push(format!("Image is {sw} px wide; cut to 384 dots.")); }
    let scale = tw as f32 / sw as f32;
    let mut th = ((sh as f32 * scale).round() as u32).max(1);
    if th > MAX_ROWS {
        warnings.push(format!("Too long ({} mm); cut to {} mm.", th / 8, MAX_ROWS / 8));
        th = MAX_ROWS;
    }
    if detected == Detected::Document && scale < 0.30 {
        warnings.push(format!("Scaled to {:.0}% — small text may fade. Try Rotate 90° or crop.", scale * 100.0));
    }
    if th > 4000 { warnings.push(format!("Long print: {:.0} cm of paper, ≈ {:.0} s.", th as f32 / 80.0, th as f32 / ps_api::ROWS_PER_SEC)); }
    let filter = if scale < 1.0 { imageops::FilterType::Lanczos3 } else { imageops::FilterType::Nearest };
    let mut g = if (tw, th) == (sw, sh) { g } else { imageops::resize(&g, tw, th, filter) };
    if o.sharpen > 0.01 { g = imageops::unsharpen(&g, 0.6 + o.sharpen * 1.6, 2); }
    // 4. adjust (photos get an automatic levels stretch first)
    if detected == Detected::Photo { auto_levels(&mut g); }
    let mut px: Vec<f32> = adjust(&g, o);
    // 5. dither
    let mode = o.dither.unwrap_or(if detected == Detected::Photo { Dither::FloydSteinberg } else { Dither::Threshold });
    let mut bm = match mode {
        Dither::FloydSteinberg => error_diffuse(&mut px, tw, th, &[(1, 0, 7.0), (-1, 1, 3.0), (0, 1, 5.0), (1, 1, 1.0)], 16.0),
        Dither::Atkinson => error_diffuse(&mut px, tw, th, &[(1, 0, 1.0), (2, 0, 1.0), (-1, 1, 1.0), (0, 1, 1.0), (1, 1, 1.0), (0, 2, 1.0)], 8.0),
        Dither::Threshold => threshold(&px, tw, th, o.threshold as f32 / 255.0),
        Dither::Ordered => ordered(&px, tw, th),
    };
    if o.boost { bm = dilate(&bm); }
    if o.invert { bm.dots.iter_mut().for_each(|d| *d = !*d); }
    // 6. center on the 384-dot line
    let mut out = Bitmap::new(PRINT_WIDTH, th);
    out.blit(&bm, ((PRINT_WIDTH - tw) / 2) as i32, 0);
    Ok((out, warnings))
}

fn adjust(g: &GrayImage, o: &JobOptions) -> Vec<f32> {
    let b = o.brightness.clamp(-100.0, 100.0) / 100.0 * 0.5;
    let c = 1.0 + o.contrast.clamp(-100.0, 100.0) / 100.0;
    let gamma = o.gamma.clamp(0.2, 3.0);
    g.pixels().map(|p| {
        let mut v = p.0[0] as f32 / 255.0;
        v = (v - 0.5) * c + 0.5 + b;
        v = v.clamp(0.0, 1.0).powf(1.0 / gamma);
        v
    }).collect()
}

fn error_diffuse(px: &mut [f32], w: u32, h: u32, kernel: &[(i32, i32, f32)], div: f32) -> Bitmap {
    let mut bm = Bitmap::new(w, h);
    let (w, h) = (w as i32, h as i32);
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let old = px[i];
            let new = if old < 0.5 { 0.0 } else { 1.0 };
            if new == 0.0 { bm.set(x as u32, y as u32, true); }
            let err = old - new;
            for &(dx, dy, k) in kernel {
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && nx < w && ny < h { px[(ny * w + nx) as usize] += err * k / div; }
            }
        }
    }
    bm
}

fn threshold(px: &[f32], w: u32, h: u32, t: f32) -> Bitmap {
    Bitmap { width: w, height: h, dots: px.iter().map(|v| *v < t).collect() }
}

fn ordered(px: &[f32], w: u32, h: u32) -> Bitmap {
    const B: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let mut bm = Bitmap::new(w, h);
    for y in 0..h { for x in 0..w {
        let t = (B[(y % 4) as usize][(x % 4) as usize] as f32 + 0.5) / 16.0;
        if px[(y * w + x) as usize] < t { bm.set(x, y, true); }
    } }
    bm
}

/// Grow black by one dot right and down: thin strokes survive the thermal head.
fn dilate(b: &Bitmap) -> Bitmap {
    let mut out = b.clone();
    for y in 0..b.height { for x in 0..b.width {
        if b.get(x, y) { continue; }
        let l = x > 0 && b.get(x - 1, y);
        let u = y > 0 && b.get(x, y - 1);
        if l || u { out.set(x, y, true); }
    } }
    out
}

/// Stretch the 1st..99th percentile to full range.
fn auto_levels(g: &mut GrayImage) {
    let mut hist = [0u32; 256];
    for p in g.pixels() { hist[p.0[0] as usize] += 1; }
    let n: u32 = hist.iter().sum();
    let (mut acc, mut lo, mut hi) = (0u32, 0u8, 255u8);
    for (i, c) in hist.iter().enumerate() { acc += c; if acc > n / 100 { lo = i as u8; break; } }
    acc = 0;
    for (i, c) in hist.iter().enumerate().rev() { acc += c; if acc > n / 100 { hi = i as u8; break; } }
    if hi <= lo + 10 { return; }
    let (lo, span) = (lo as f32, (hi - lo) as f32);
    for p in g.pixels_mut() { p.0[0] = (((p.0[0] as f32 - lo) / span).clamp(0.0, 1.0) * 255.0) as u8; }
}
