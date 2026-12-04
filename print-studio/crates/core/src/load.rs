//! Decode uploads: images, PDF (poppler or sips), HEIC (sips/heif-convert), SVG (resvg), text, raw ESC/POS.
use anyhow::{bail, Context, Result};
use image::{DynamicImage, GenericImageView, GrayImage};
use ps_api::{Detected, Rect};
use std::process::Command;

pub enum Source {
    Raster(DynamicImage),
    Text(String),
    Raw(Vec<u8>),
}

pub struct Loaded {
    pub name: String,
    pub format: String,
    pub bytes: u64,
    pub pages: u32,
    pub page: u32,
    pub detected: Detected,
    pub content: Option<Rect>,
    pub source: Source,
    pub notes: Vec<String>,
}

impl Loaded {
    pub fn size(&self) -> (u32, u32) {
        match &self.source { Source::Raster(i) => i.dimensions(), _ => (0, 0) }
    }
}

fn ext(name: &str) -> String { name.rsplit('.').next().unwrap_or("").to_ascii_lowercase() }

pub fn sniff(name: &str, data: &[u8]) -> &'static str {
    let e = ext(name);
    if data.starts_with(b"%PDF") { return "PDF"; }
    if data.len() > 12 && &data[4..8] == b"ftyp" && matches!(&data[8..12], b"heic" | b"heix" | b"mif1" | b"msf1" | b"hevc" | b"avif") {
        return if &data[8..12] == b"avif" { "AVIF" } else { "HEIC" };
    }
    let head = String::from_utf8_lossy(&data[..data.len().min(512)]).to_ascii_lowercase();
    if e == "svg" || head.contains("<svg") { return "SVG"; }
    if let Ok(f) = image::guess_format(data) {
        return match f {
            image::ImageFormat::Png => "PNG", image::ImageFormat::Jpeg => "JPEG", image::ImageFormat::WebP => "WEBP",
            image::ImageFormat::Gif => "GIF", image::ImageFormat::Bmp => "BMP", image::ImageFormat::Tiff => "TIFF",
            _ => "IMAGE",
        };
    }
    if e == "bin" || e == "prn" || data.first() == Some(&0x1b) { return "ESC/POS"; }
    if std::str::from_utf8(data).is_ok() { return if e == "md" || e == "markdown" { "Markdown" } else { "Text" }; }
    "unknown"
}

pub fn load(name: &str, data: &[u8], page: u32) -> Result<Loaded> {
    let format = sniff(name, data);
    let mut notes = Vec::new();
    let mut pages = 1;
    let page = page.max(1);
    let source = match format {
        "PDF" => {
            pages = pdf_pages(data).unwrap_or(1);
            if page > pages { bail!("page {page} out of range (1–{pages})"); }
            Source::Raster(render_pdf(data, page)?)
        }
        "HEIC" | "AVIF" => Source::Raster(convert_external(data, format)?),
        "SVG" => Source::Raster(render_svg(data)?),
        "ESC/POS" => Source::Raw(data.to_vec()),
        "Text" | "Markdown" => Source::Text(String::from_utf8_lossy(data).replace("\r\n", "\n")),
        "unknown" => bail!("unsupported file type"),
        _ => Source::Raster(image::load_from_memory(data).context("decoding image")?),
    };
    let (detected, content) = match &source {
        Source::Raster(img) => {
            let g = to_luma(img);
            let det = if format == "PDF" || format == "SVG" { Detected::Document } else { classify(&g) };
            (det, content_bounds(&g))
        }
        Source::Text(_) => (Detected::Text, None),
        Source::Raw(_) => (Detected::Raw, None),
    };
    if format == "ESC/POS" { notes.push("Raw ESC/POS: sent to the printer unchanged.".into()); }
    Ok(Loaded { name: name.to_string(), format: format.to_string(), bytes: data.len() as u64, pages, page, detected, content, source, notes })
}

/// Grayscale with transparency flattened onto white.
pub fn to_luma(img: &DynamicImage) -> GrayImage {
    let rgba = img.to_rgba8();
    GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y).0;
        let a = p[3] as f32 / 255.0;
        let l = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
        image::Luma([(l * a + 255.0 * (1.0 - a)).round() as u8])
    })
}

/// Mostly flat white/black → document (threshold), otherwise photo (dither).
pub fn classify(g: &GrayImage) -> Detected {
    let n = g.pixels().len().max(1) as f32;
    let extreme = g.pixels().filter(|p| p.0[0] > 225 || p.0[0] < 35).count() as f32;
    if extreme / n > 0.72 { Detected::Document } else { Detected::Photo }
}

/// Bounding box of non-white content, ignoring isolated specks.
pub fn content_bounds(g: &GrayImage) -> Option<Rect> {
    let (w, h) = g.dimensions();
    if w < 8 || h < 8 { return None; }
    let ink = |v: u8| v < 230;
    let rows: Vec<u32> = (0..h).map(|y| (0..w).filter(|&x| ink(g.get_pixel(x, y).0[0])).count() as u32).collect();
    let cols: Vec<u32> = (0..w).map(|x| (0..h).filter(|&y| ink(g.get_pixel(x, y).0[0])).count() as u32).collect();
    let (tr, tc) = ((w / 500).max(1), (h / 500).max(1));
    let y0 = rows.iter().position(|&c| c >= tr)? as u32;
    let y1 = (rows.len() - 1 - rows.iter().rev().position(|&c| c >= tr)?) as u32;
    let x0 = cols.iter().position(|&c| c >= tc)? as u32;
    let x1 = (cols.len() - 1 - cols.iter().rev().position(|&c| c >= tc)?) as u32;
    let pad = ((x1 - x0).max(y1 - y0) / 60).max(2);
    let r = Rect { x: x0.saturating_sub(pad), y: y0.saturating_sub(pad), w: 0, h: 0 };
    let r = Rect { w: (x1 + pad).min(w - 1) - r.x + 1, h: (y1 + pad).min(h - 1) - r.y + 1, ..r };
    // Only worth trimming if it removes something.
    (r.w < w * 97 / 100 || r.h < h * 97 / 100).then_some(r)
}

fn which(cmd: &str) -> Option<std::path::PathBuf> {
    let extra = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"];
    std::env::var("PATH").unwrap_or_default().split(':').map(|s| s.to_string())
        .chain(extra.iter().map(|s| s.to_string()))
        .map(|d| std::path::Path::new(&d).join(cmd)).find(|p| p.is_file())
}

fn pdf_pages(data: &[u8]) -> Option<u32> {
    let tool = which("pdfinfo")?;
    let dir = tempfile::tempdir().ok()?;
    let f = dir.path().join("in.pdf");
    std::fs::write(&f, data).ok()?;
    let out = Command::new(tool).arg(&f).output().ok()?;
    String::from_utf8_lossy(&out.stdout).lines().find_map(|l| l.strip_prefix("Pages:").and_then(|v| v.trim().parse().ok()))
}

fn render_pdf(data: &[u8], page: u32) -> Result<DynamicImage> {
    let dir = tempfile::tempdir()?;
    let f = dir.path().join("in.pdf");
    std::fs::write(&f, data)?;
    if let Some(tool) = which("pdftoppm") {
        let out = dir.path().join("page");
        let st = Command::new(tool).args(["-r", "200", "-png", "-singlefile", "-f", &page.to_string(), "-l", &page.to_string()])
            .arg(&f).arg(&out).status()?;
        if st.success() { return Ok(image::open(dir.path().join("page.png"))?); }
    }
    if cfg!(target_os = "macos") && page == 1 {
        return sips(&f, dir.path());
    }
    bail!("cannot render PDF: install poppler (pdftoppm)")
}

fn sips(input: &std::path::Path, dir: &std::path::Path) -> Result<DynamicImage> {
    let out = dir.join("out.png");
    let st = Command::new("/usr/bin/sips").args(["-s", "format", "png"]).arg(input).arg("--out").arg(&out)
        .stdout(std::process::Stdio::null()).status()?;
    if !st.success() { bail!("sips failed"); }
    Ok(image::open(out)?)
}

fn convert_external(data: &[u8], format: &str) -> Result<DynamicImage> {
    let dir = tempfile::tempdir()?;
    let f = dir.path().join("in.heic");
    std::fs::write(&f, data)?;
    if cfg!(target_os = "macos") { return sips(&f, dir.path()); }
    if let Some(tool) = which("heif-convert").or_else(|| which("heif-dec")) {
        let out = dir.path().join("out.png");
        if Command::new(tool).arg(&f).arg(&out).status()?.success() { return Ok(image::open(out)?); }
    }
    bail!("cannot decode {format} on this system (install libheif-examples)")
}

fn render_svg(data: &[u8]) -> Result<DynamicImage> {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_data(data, &opt)?;
    let size = tree.size();
    // Render at about 2× print width for good downsampling.
    let scale = (768.0 / size.width()).clamp(0.1, 8.0);
    let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
    let mut pm = resvg::tiny_skia::Pixmap::new(w.max(1), h.max(1)).context("svg size")?;
    pm.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
    let img = image::RgbaImage::from_raw(pm.width(), pm.height(), pm.take()).context("svg buffer")?;
    Ok(DynamicImage::ImageRgba8(img))
}
