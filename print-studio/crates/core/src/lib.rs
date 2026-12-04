//! Rendering pipeline for 58 mm thermal printers: input files → 1-bit 384-dot bitmap → ESC/POS.
pub mod bitmap;
pub mod escpos;
pub mod load;
pub mod process;
pub mod text;

pub use bitmap::Bitmap;
pub use load::{Loaded, Source};

use ps_api::{JobOptions, Kind, PreviewResponse, PRINT_WIDTH, ROWS_PER_SEC};

/// Result of rendering a job: what goes to the printer and what the user sees.
pub struct Rendered {
    pub bitmap: Bitmap,
    /// Bytes for the printer (one copy, includes init and feed).
    pub payload: Vec<u8>,
    pub warnings: Vec<String>,
}

impl Rendered {
    pub fn preview(&self, x_offset: i32) -> anyhow::Result<PreviewResponse> {
        let shown = self.bitmap.shifted(x_offset);
        let png = shown.to_png()?;
        use base64::Engine;
        Ok(PreviewResponse {
            png: format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)),
            width: self.bitmap.width,
            height: self.bitmap.height,
            bytes: self.payload.len() as u64,
            est_ms: est_ms(self.bitmap.height),
            length_mm: self.bitmap.height as f32 / 8.0,
            warnings: self.warnings.clone(),
        })
    }
}

pub fn est_ms(rows: u32) -> u64 { (rows as f32 / ROWS_PER_SEC * 1000.0) as u64 + 300 }

/// Render a job from an optional loaded source. Text jobs need no source.
pub fn render(src: Option<&Loaded>, opts: &JobOptions, x_offset: i32) -> anyhow::Result<Rendered> {
    let use_text = opts.kind == Kind::Text || matches!(src.map(|s| &s.source), Some(Source::Text(_)));
    if use_text {
        let mut o = opts.clone();
        if let Some(Loaded { source: Source::Text(t), .. }) = src {
            if o.text.is_empty() { o.text = t.clone(); }
        }
        return text::render(&o, x_offset);
    }
    let src = src.ok_or_else(|| anyhow::anyhow!("no file uploaded"))?;
    match &src.source {
        Source::Raw(bytes) => Ok(Rendered {
            bitmap: Bitmap::new(PRINT_WIDTH, 1),
            payload: bytes.clone(),
            warnings: vec!["Raw ESC/POS data is sent as-is; no preview.".into()],
        }),
        Source::Text(_) => unreachable!(),
        Source::Raster(img) => {
            let (bitmap, warnings) = process::process(img, opts, src.detected)?;
            let payload = escpos::raster_job(&bitmap.shifted(x_offset), opts.feed_lines);
            Ok(Rendered { bitmap, payload, warnings })
        }
    }
}

/// Calibration page: border, ruler every 8 dots, centre mark, offset label.
pub fn test_page(x_offset: i32, feed: u8) -> anyhow::Result<Rendered> {
    let w = PRINT_WIDTH;
    let mut bm = Bitmap::new(w, 120);
    for x in 0..w { for y in [0u32, 1, 118, 119] { bm.set(x, y, true); } }
    for y in 0..120 { for x in [0u32, 1, w - 2, w - 1] { bm.set(x, y, true); } }
    for x in (0..w).step_by(8) { let h = if x % 48 == 0 { 28 } else { 12 }; for y in 2..2 + h { bm.set(x, y, true); } }
    for y in 40..118 { bm.set(w / 2, y, true); bm.set(w / 2 - 1, y, true); }
    let opts = ps_api::JobOptions {
        kind: Kind::Text, size: 22.0, align: ps_api::Align::Center, margin: 8,
        text: format!("## Print Studio test page\n384 dots · 48 mm · offset {x_offset:+}\nBoth borders should be visible\nwith equal white margins."),
        ..Default::default()
    };
    let t = text::render(&opts, 0)?;
    let mut page = Bitmap::new(w, bm.height + t.bitmap.height + 8);
    page.blit(&bm, 0, 0);
    page.blit(&t.bitmap, 0, bm.height as i32 + 8);
    let payload = escpos::raster_job(&page.shifted(x_offset), feed);
    Ok(Rendered { bitmap: page, payload, warnings: vec![] })
}
