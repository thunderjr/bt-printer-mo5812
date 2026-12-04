//! Text jobs: rendered with system fonts (WYSIWYG), or sent as CP1252 text in the printer's font.
use crate::{escpos, Bitmap, Rendered};
use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight};
use ps_api::{Align, JobOptions, TextMode, PRINT_WIDTH};
use std::sync::{Mutex, OnceLock};

struct Fonts { fs: FontSystem, cache: SwashCache }
fn fonts() -> &'static Mutex<Fonts> {
    static F: OnceLock<Mutex<Fonts>> = OnceLock::new();
    F.get_or_init(|| Mutex::new(Fonts { fs: FontSystem::new(), cache: SwashCache::new() }))
}

/// Load the font database early (it scans system fonts, ~0.5 s).
pub fn warm_up() { drop(fonts().lock()); }

pub fn families() -> Vec<String> {
    let f = fonts().lock().unwrap();
    let mut v: Vec<String> = f.fs.db().faces().filter_map(|face| face.families.first().map(|(n, _)| n.clone()))
        .filter(|n| !n.starts_with('.')).collect();
    v.sort_by_key(|s| s.to_lowercase());
    v.dedup();
    v
}

fn family(name: &str) -> Family<'_> {
    match name.trim().to_ascii_lowercase().as_str() {
        "" | "sans-serif" | "sans" => Family::SansSerif,
        "serif" => Family::Serif,
        "monospace" | "mono" => Family::Monospace,
        _ => Family::Name(name.trim()),
    }
}

fn align(a: Align) -> cosmic_text::Align {
    match a { Align::Left => cosmic_text::Align::Left, Align::Center => cosmic_text::Align::Center, Align::Right => cosmic_text::Align::Right }
}

enum Block<'a> { Text { text: &'a str, size: f32, bold: bool, italic: bool }, Rule, Gap(f32) }

/// Tiny markdown subset: `# `, `## `, `---`, `*italic*` lines, blank lines.
fn blocks<'a>(text: &'a str, size: f32, bold: bool) -> Vec<Block<'a>> {
    text.split('\n').map(|line| {
        let t = line.trim_end();
        if t.is_empty() { Block::Gap(size * 0.6) }
        else if matches!(t.trim(), "---" | "***" | "___") { Block::Rule }
        else if let Some(h) = t.strip_prefix("# ") { Block::Text { text: h, size: size * 1.6, bold: true, italic: false } }
        else if let Some(h) = t.strip_prefix("## ") { Block::Text { text: h, size: size * 1.25, bold: true, italic: false } }
        else if t.len() > 2 && t.starts_with('*') && t.ends_with('*') && !t.starts_with("**") {
            Block::Text { text: &t[1..t.len() - 1], size, bold, italic: true }
        } else { Block::Text { text: t, size, bold, italic: false } }
    }).collect()
}

/// Render lines of text into a 384-wide coverage canvas, then threshold to 1-bit.
fn draw(o: &JobOptions, items: &[Block], fam: &str) -> Bitmap {
    let mut f = fonts().lock().unwrap();
    let Fonts { fs, cache } = &mut *f;
    let margin = o.margin.min(120) as f32;
    let width = PRINT_WIDTH as f32 - 2.0 * margin;
    let mut cov: Vec<u8> = Vec::new();
    let mut y_off: i32 = 0;
    let w = PRINT_WIDTH as i32;
    let ensure = |cov: &mut Vec<u8>, rows: i32| { let need = (rows.max(0) * w) as usize; if cov.len() < need { cov.resize(need, 0); } };
    for b in items {
        match b {
            Block::Gap(h) => { y_off += (*h * o.line_spacing.clamp(0.8, 3.0)) as i32; }
            Block::Rule => {
                let h = (o.size * 0.4).max(6.0) as i32;
                ensure(&mut cov, y_off + h);
                let ry = y_off + h / 2 - 1;
                for yy in ry..ry + 2 { for x in margin as i32..(w - margin as i32) { cov[(yy * w + x) as usize] = 255; } }
                y_off += h;
            }
            Block::Text { text, size, bold, italic } => {
                let size = size.clamp(8.0, 300.0);
                let mut buf = Buffer::new(fs, Metrics::new(size, size * o.line_spacing.clamp(0.8, 3.0)));
                buf.set_size(Some(width), None);
                let mut attrs = Attrs::new().family(family(fam));
                if *bold { attrs = attrs.weight(Weight::BOLD); }
                if *italic { attrs = attrs.style(Style::Italic); }
                buf.set_text(text, &attrs, Shaping::Advanced, Some(align(o.align)));
                buf.shape_until_scroll(fs, false);
                let height = buf.layout_runs().map(|r| r.line_top + r.line_height).fold(0.0f32, f32::max).ceil() as i32;
                ensure(&mut cov, y_off + height + 2);
                let base = y_off;
                let total = cov.len() as i32 / w;
                buf.draw(fs, cache, Color::rgb(0, 0, 0), |x, y, ww, hh, c| {
                    let a = c.a();
                    if a == 0 { return; }
                    for yy in y..y + hh as i32 { for xx in x..x + ww as i32 {
                        let (px, py) = (xx + margin as i32, yy + base);
                        if px >= 0 && px < w && py >= 0 && py < total {
                            let i = (py * w + px) as usize;
                            cov[i] = cov[i].max(a);
                        }
                    } }
                });
                y_off += height;
            }
        }
    }
    let h = (cov.len() as i32 / w).max(1) as u32;
    let mut bm = Bitmap { width: PRINT_WIDTH, height: h, dots: cov.iter().map(|a| *a >= 110).collect() };
    if bm.dots.len() < (PRINT_WIDTH * h) as usize { bm.dots.resize((PRINT_WIDTH * h) as usize, false); }
    bm
}

pub fn render(o: &JobOptions, x_offset: i32) -> anyhow::Result<Rendered> {
    if o.text.trim().is_empty() {
        // Blank text with a feed: just advance the paper (used by `print - --follow` at the end).
        if o.feed_lines > 0 && !o.text.is_empty() {
            let mut payload = escpos::INIT.to_vec();
            payload.extend_from_slice(&escpos::feed_cmd(o.feed_lines));
            return Ok(Rendered { bitmap: Bitmap::new(PRINT_WIDTH, 1), payload, warnings: vec![] });
        }
        anyhow::bail!("nothing to print: text is empty");
    }
    let mut warnings = Vec::new();
    match o.text_mode {
        TextMode::Rendered => {
            let mut bm = draw(o, &blocks(&o.text, o.size, o.bold), &o.font);
            bm.trim_bottom();
            let mut top = Bitmap::new(PRINT_WIDTH, bm.height + 8);
            top.blit(&bm, 0, 4);
            let payload = escpos::raster_job(&top.shifted(x_offset), o.feed_lines);
            Ok(Rendered { bitmap: top, payload, warnings })
        }
        TextMode::PrinterFont => {
            // Font A is 12×24 dots → 32 columns; ESC ! 0x30 doubles both (16 columns).
            let (mode, cols, scale) = if o.size >= 40.0 { (0x30u8, 16usize, 2.0f32) } else if o.size >= 32.0 { (0x10, 32, 1.0) } else { (0x00, 32, 1.0) };
            let wrapped = wrap(&o.text, cols);
            let (txt, bad) = escpos::cp1252(&wrapped);
            if !bad.is_empty() { warnings.push(format!("Not in CP1252, printed as '?': {}", bad.iter().collect::<String>())); }
            let mut p = Vec::new();
            p.extend_from_slice(escpos::INIT);
            p.extend_from_slice(escpos::CANCEL_KANJI);
            p.extend_from_slice(&[0x1b, b't', 16, 0x1b, b'a', match o.align { Align::Left => 0, Align::Center => 1, Align::Right => 2 }]);
            p.extend_from_slice(&[0x1b, b'!', mode, 0x1b, b'E', o.bold as u8]);
            p.extend_from_slice(&txt);
            p.push(b'\n');
            p.extend_from_slice(b"\x1b@");
            p.extend_from_slice(&escpos::feed_cmd(o.feed_lines));
            // Preview: monospace approximation of Font A.
            let mut po = o.clone();
            po.margin = 0; po.line_spacing = 1.0; po.size = 20.0 * scale * if mode == 0x10 { 1.0 } else { 1.0 };
            let lines: Vec<Block> = wrapped.split('\n').map(|l| if l.is_empty() { Block::Gap(po.size) } else { Block::Text { text: l, size: po.size, bold: o.bold, italic: false } }).collect();
            let mut bm = draw(&po, &lines, "monospace");
            bm.trim_bottom();
            warnings.push("Printer font preview is approximate.".into());
            Ok(Rendered { bitmap: bm, payload: p, warnings })
        }
    }
}

/// Greedy word wrap at `cols` characters.
pub fn wrap(text: &str, cols: usize) -> String {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let wl = word.chars().count();
            let ll = line.chars().count();
            if ll > 0 && ll + 1 + wl > cols { out.push(std::mem::take(&mut line)); }
            if !line.is_empty() { line.push(' '); }
            line.push_str(word);
            while line.chars().count() > cols {
                let head: String = line.chars().take(cols).collect();
                let tail: String = line.chars().skip(cols).collect();
                out.push(head); line = tail;
            }
        }
        out.push(line);
    }
    out.join("\n")
}
