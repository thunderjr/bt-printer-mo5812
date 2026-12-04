use crate::config::Config;
use anyhow::{bail, Context, Result};
use ps_api::*;
use std::io::Read;

#[derive(clap::Args)]
pub struct ClientArgs {
    /// Service URL (default: PRINT_STUDIO_URL, then the local config's port).
    #[arg(long, env = "PRINT_STUDIO_URL")]
    pub server: Option<String>,
    /// Print raw JSON.
    #[arg(long)]
    pub json: bool,
}

#[derive(clap::Args)]
pub struct PrintArgs {
    /// File to print (image, PDF, HEIC, SVG, TXT/MD, raw .bin). Use - for stdin.
    pub file: Option<String>,
    /// Print this text instead of a file (\n for new lines, # heading, --- rule).
    #[arg(short, long)]
    pub text: Option<String>,
    #[arg(long, value_parser = ["width", "original", "custom"])]
    pub fit: Option<String>,
    /// Width in dots (implies --fit custom).
    #[arg(long)]
    pub width: Option<u32>,
    #[arg(long, value_parser = ["fs", "atkinson", "threshold", "ordered"])]
    pub dither: Option<String>,
    #[arg(long)]
    pub threshold: Option<u8>,
    #[arg(long, allow_hyphen_values = true)]
    pub brightness: Option<f32>,
    #[arg(long, allow_hyphen_values = true)]
    pub contrast: Option<f32>,
    #[arg(long)]
    pub gamma: Option<f32>,
    #[arg(long)]
    pub rotate: Option<u16>,
    #[arg(long)]
    pub invert: bool,
    /// Keep page margins (no auto-trim).
    #[arg(long)]
    pub no_trim: bool,
    /// Thicken small text.
    #[arg(long)]
    pub boost: bool,
    #[arg(long)]
    pub page: Option<u32>,
    /// Text size in dots (26 ≈ 3.3 mm).
    #[arg(long)]
    pub size: Option<f32>,
    #[arg(long)]
    pub font: Option<String>,
    #[arg(long)]
    pub bold: bool,
    #[arg(long, value_parser = ["left", "center", "right"])]
    pub align: Option<String>,
    /// Use the printer's built-in font (CP1252, faster).
    #[arg(long)]
    pub printer_font: bool,
    #[arg(long, default_value_t = 1)]
    pub copies: u8,
    #[arg(long)]
    pub feed: Option<u8>,
    #[arg(long)]
    pub title: Option<String>,
    /// Return as soon as the job is queued.
    #[arg(long)]
    pub no_wait: bool,
    /// Stream stdin: print lines as they arrive (use with `-`). Ctrl-C prints what is left and stops.
    #[arg(short = 'f', long)]
    pub follow: bool,
    /// With --follow: send a batch after this many ms without new lines.
    #[arg(long, default_value_t = 400)]
    pub flush_ms: u64,
    /// Only render the preview to this PNG; do not print.
    #[arg(long)]
    pub preview: Option<String>,
    #[command(flatten)]
    pub client: ClientArgs,
}

#[derive(clap::Args)]
pub struct RenderArgs {
    pub file: Option<String>,
    #[arg(short, long)]
    pub text: Option<String>,
    #[arg(short, long, default_value = "preview.png")]
    pub out: String,
}

pub fn base(c: &ClientArgs) -> String {
    c.server.clone().unwrap_or_else(|| Config::load().map(|(_, c)| c.local_url()).unwrap_or_else(|_| "http://127.0.0.1:8765".into())).trim_end_matches('/').to_string()
}

pub fn http() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(180)).build().unwrap()
}

pub fn check(r: reqwest::blocking::Response) -> Result<reqwest::blocking::Response> {
    if r.status().is_success() { return Ok(r); }
    let st = r.status();
    let body = r.text().unwrap_or_default();
    let msg = serde_json::from_str::<ApiError>(&body).map(|e| e.error).unwrap_or(body);
    bail!("{st}: {msg}")
}

fn options(a: &PrintArgs) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    let mut put = |k: &str, v: serde_json::Value| { m.insert(k.into(), v); };
    if let Some(v) = &a.fit { put("fit", v.as_str().into()); }
    if let Some(v) = a.width { put("width_dots", v.into()); put("fit", "custom".into()); }
    if let Some(v) = &a.dither { put("dither", match v.as_str() { "fs" => "floyd_steinberg", x => x }.into()); }
    if let Some(v) = a.threshold { put("threshold", v.into()); }
    if let Some(v) = a.brightness { put("brightness", v.into()); }
    if let Some(v) = a.contrast { put("contrast", v.into()); }
    if let Some(v) = a.gamma { put("gamma", v.into()); }
    if let Some(v) = a.rotate { put("rotate", v.into()); }
    if a.invert { put("invert", true.into()); }
    if a.no_trim { put("auto_trim", false.into()); }
    if a.boost { put("boost", true.into()); }
    if let Some(v) = a.page { put("page", v.into()); }
    if let Some(v) = a.size { put("size", v.into()); }
    if let Some(v) = &a.font { put("font", v.as_str().into()); }
    if a.bold { put("bold", true.into()); }
    if let Some(v) = &a.align { put("align", v.as_str().into()); }
    if a.printer_font { put("text_mode", "printer_font".into()); }
    put("copies", a.copies.into());
    if let Some(v) = a.feed { put("feed_lines", v.into()); }
    if let Some(v) = &a.title { put("title", v.as_str().into()); }
    serde_json::Value::Object(m)
}

/// Read the input: (filename, bytes) or text.
fn input(a: &PrintArgs) -> Result<(Option<(String, Vec<u8>)>, Option<String>)> {
    if let Some(t) = &a.text { return Ok((None, Some(t.replace("\\n", "\n")))); }
    match a.file.as_deref() {
        None => bail!("give a FILE, - for stdin, or --text"),
        Some("-") => {
            let mut b = Vec::new();
            std::io::stdin().read_to_end(&mut b)?;
            match String::from_utf8(b) { Ok(s) => Ok((None, Some(s))), Err(e) => Ok((Some(("stdin".into(), e.into_bytes())), None)) }
        }
        Some(p) => {
            let data = std::fs::read(p).with_context(|| format!("reading {p}"))?;
            let name = std::path::Path::new(p).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.into());
            Ok((Some((name, data)), None))
        }
    }
}

pub fn print(a: PrintArgs) -> Result<()> {
    if a.follow { return follow(a); }
    let url = base(&a.client);
    let (file, text) = input(&a)?;
    let mut opts = options(&a);
    if text.is_some() { opts["kind"] = "text".into(); }
    let c = http();
    if let Some(out) = &a.preview {
        // Upload, then ask for the preview.
        let mut o: JobOptions = serde_json::from_value(opts.clone())?;
        let upload_id = match file {
            Some((name, data)) => {
                let form = reqwest::blocking::multipart::Form::new().part("file", reqwest::blocking::multipart::Part::bytes(data).file_name(name));
                let info: UploadInfo = check(c.post(format!("{url}/api/uploads")).multipart(form).send()?)?.json()?;
                if o.kind == Kind::Image { o.kind = info.suggested.kind; }
                if let Some(t) = info.text { o.text = t; o.kind = Kind::Text; }
                Some(info.id)
            }
            None => { o.text = text.unwrap_or_default(); o.kind = Kind::Text; None }
        };
        let p: PreviewResponse = check(c.post(format!("{url}/api/preview")).json(&PreviewRequest { upload_id, options: o }).send()?)?.json()?;
        use base64::Engine;
        let b64 = p.png.split(',').nth(1).unwrap_or("");
        std::fs::write(out, base64::engine::general_purpose::STANDARD.decode(b64)?)?;
        println!("{out}: {}×{} dots, {:.1} mm, ≈{:.1} s{}", p.width, p.height, p.length_mm, p.est_ms as f32 / 1000.0,
                 if p.warnings.is_empty() { String::new() } else { format!("\n  ! {}", p.warnings.join("\n  ! ")) });
        return Ok(());
    }
    let mut form = reqwest::blocking::multipart::Form::new().text("options", opts.to_string());
    if let Some((name, data)) = file { form = form.part("file", reqwest::blocking::multipart::Part::bytes(data).file_name(name)); }
    if let Some(t) = text { form = form.text("text", t); }
    let wait = if a.no_wait { "0" } else { "1" };
    let job: JobInfo = check(c.post(format!("{url}/api/print?wait={wait}")).multipart(form).send()?)?.json()?;
    if a.client.json { println!("{}", serde_json::to_string_pretty(&job)?); }
    else { print_job(&job); }
    if job.state == JobState::Failed { std::process::exit(2); }
    Ok(())
}

fn print_job(j: &JobInfo) {
    let st = match j.state { JobState::Queued => "queued", JobState::Printing => "printing", JobState::Done => "printed", JobState::Failed => "FAILED" };
    println!("#{:<4} {:<8} {:<30} {}×{} dots{}{}", j.id, st, j.title, j.width, j.height,
             if j.copies > 1 { format!(" ×{}", j.copies) } else { String::new() },
             j.error.as_ref().map(|e| format!("  — {e}")).unwrap_or_default());
}

pub fn status(a: ClientArgs) -> Result<()> {
    let s: PrinterStatus = check(http().get(format!("{}/api/status?refresh=1", base(&a))).send()?)?.json()?;
    if a.json { println!("{}", serde_json::to_string_pretty(&s)?); return Ok(()); }
    println!("{:?}: {}\n  link: {} {}{}\n  queue: {}{}", s.state, s.detail, s.transport, s.address,
             s.last_connect_ms.map(|m| format!(" (connected in {m} ms)")).unwrap_or_default(), s.queue,
             s.firmware.map(|f| format!("\n  firmware: {f} {}", s.maker.unwrap_or_default())).unwrap_or_default());
    if s.state != PrinterState::Ready { std::process::exit(1); }
    Ok(())
}

pub fn jobs(a: ClientArgs) -> Result<()> {
    let js: Vec<JobInfo> = check(http().get(format!("{}/api/jobs", base(&a))).send()?)?.json()?;
    if a.json { println!("{}", serde_json::to_string_pretty(&js)?); } else { js.iter().take(20).for_each(print_job); }
    Ok(())
}

pub fn test_page(a: ClientArgs) -> Result<()> {
    let j: JobInfo = check(http().post(format!("{}/api/test-page", base(&a))).send()?)?.json()?;
    print_job(&j);
    Ok(())
}

pub fn render(a: RenderArgs) -> Result<()> {
    let r = if let Some(t) = a.text {
        ps_core::render(None, &JobOptions { kind: Kind::Text, text: t.replace("\\n", "\n"), ..Default::default() }, 0)?
    } else {
        let p = a.file.context("give a FILE or --text")?;
        let data = std::fs::read(&p)?;
        let l = ps_core::load::load(&p, &data, 1)?;
        println!("{}: {} {:?} {:?}", p, l.format, l.size(), l.detected);
        ps_core::render(Some(&l), &JobOptions { kind: Kind::File, ..Default::default() }, 0)?
    };
    std::fs::write(&a.out, r.bitmap.to_png()?)?;
    println!("{}: {}×{} dots, {} bytes ESC/POS{}", a.out, r.bitmap.width, r.bitmap.height, r.payload.len(),
             if r.warnings.is_empty() { String::new() } else { format!("\n  ! {}", r.warnings.join("\n  ! ")) });
    Ok(())
}

/// `print - --follow`: print stdin line by line as it arrives, with no paper feed between batches.
fn follow(a: PrintArgs) -> Result<()> {
    use std::io::BufRead;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc};
    use std::time::Duration;
    if a.text.is_some() || a.file.as_deref().is_some_and(|f| f != "-") || a.preview.is_some() {
        bail!("--follow streams stdin: use `print-studio print - --follow`");
    }
    let url = base(&a.client);
    let c = http();
    let mut opts = options(&a);
    opts["kind"] = "text".into();
    let feed_end = a.feed.unwrap_or(3);
    let (tx, rx) = mpsc::channel::<Option<String>>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            match line { Ok(l) => if tx.send(Some(l)).is_err() { return }, Err(_) => break }
        }
        let _ = tx.send(None);
    });
    // Ctrl-C ends the stream gracefully: whatever is buffered still prints, then the paper feeds.
    let stop = Arc::new(AtomicBool::new(false));
    { let stop = stop.clone(); ctrlc::set_handler(move || stop.store(true, Ordering::SeqCst))?; }
    let send = |text: String, feed: u8| -> Result<JobInfo> {
        let mut o = opts.clone();
        o["feed_lines"] = feed.into();
        let form = reqwest::blocking::multipart::Form::new().text("options", o.to_string()).text("text", text);
        let job: JobInfo = check(c.post(format!("{url}/api/print?wait=1")).multipart(form).send()?)?.json()?;
        if job.state == JobState::Failed { bail!("printing stopped: {}", job.error.unwrap_or_default()); }
        Ok(job)
    };
    eprintln!("streaming to {url} — Ctrl-C to finish");
    let (mut batch, mut total, mut eof) = (Vec::<String>::new(), 0usize, false);
    while !eof {
        match rx.recv_timeout(Duration::from_millis(a.flush_ms.max(50))) {
            Ok(Some(l)) => { batch.push(l); if batch.len() < 32 && !stop.load(Ordering::SeqCst) { continue; } }
            Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => eof = true,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if stop.load(Ordering::SeqCst) {
            eof = true;
            while let Ok(Some(l)) = rx.try_recv() { batch.push(l); }
        }
        if !batch.is_empty() {
            // Empty lines alone would be dropped by the renderer; keep them as spacing.
            let text = batch.iter().map(|l| if l.trim().is_empty() { " " } else { l.as_str() }).collect::<Vec<_>>().join("\n");
            let j = send(text, if eof { feed_end } else { 0 })?;
            total += batch.len();
            if a.client.json { println!("{}", serde_json::to_string(&j)?); } else { eprintln!("#{:<4} {} line(s), {} total", j.id, batch.len(), total); }
            batch.clear();
        } else if eof && total > 0 && feed_end > 0 {
            send("\n".into(), feed_end)?;
        }
    }
    eprintln!("done: {total} line(s) printed");
    Ok(())
}
