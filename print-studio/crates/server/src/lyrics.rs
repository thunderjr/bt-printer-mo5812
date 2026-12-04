//! `print-studio lyrics`: print timed lyrics (SRT or LRC) on the paper, optionally playing the song.
use crate::cli::{base, check, http, ClientArgs};
use anyhow::{bail, Context, Result};
use ps_api::JobInfo;
pub use ps_api::lyrics::{fmt, parse, parse_lrc, parse_time, Cue};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(clap::Args)]
pub struct LyricsArgs {
    /// Lyrics file: .srt (subtitles) or .lrc ([mm:ss.xx] lines).
    pub file: String,
    /// Play this audio file in sync (afplay on macOS, ffplay/mpv elsewhere or when seeking).
    #[arg(short, long)]
    pub audio: Option<String>,
    #[command(flatten)]
    pub play: PlayOpts,
}

/// Playback and text options shared by `lyrics` and `song`.
#[derive(clap::Args)]
pub struct PlayOpts {
    /// Shift all lyrics by this many ms (positive = later). Use to fix files that are early/late.
    #[arg(long, allow_hyphen_values = true, default_value_t = 0)]
    pub offset_ms: i64,
    /// Send each line this many ms early so the paper moves on the beat (print latency).
    #[arg(long, default_value_t = 250)]
    pub lead_ms: u64,
    /// Start from this position (e.g. 1:30 or 90.5).
    #[arg(long)]
    pub start: Option<String>,
    /// Print a title line before the first lyric.
    #[arg(long)]
    pub title: Option<String>,
    /// Don't print a title line.
    #[arg(long)]
    pub no_title: bool,
    /// Text size in dots.
    #[arg(long, default_value_t = 30.0)]
    pub size: f32,
    #[arg(long, default_value = "center", value_parser = ["left", "center", "right"])]
    pub align: String,
    #[arg(long)]
    pub bold: bool,
    #[arg(long)]
    pub font: Option<String>,
    /// Use the printer's built-in font (faster, CP1252 only).
    #[arg(long)]
    pub printer_font: bool,
    /// Blank lines fed at the end.
    #[arg(long, default_value_t = 4)]
    pub feed: u8,
    /// Show the timing in the terminal without printing.
    #[arg(long)]
    pub dry_run: bool,
    #[command(flatten)]
    pub client: ClientArgs,
}


fn spawn_audio(path: &str, start_ms: i64) -> Result<std::process::Child> {
    use std::process::{Command, Stdio};
    let start = format!("{:.3}", start_ms as f64 / 1000.0);
    let which = |c: &str| std::process::Command::new("sh").args(["-c", &format!("command -v {c}")]).output().map(|o| o.status.success()).unwrap_or(false);
    let mut cmd = if cfg!(target_os = "macos") && start_ms == 0 {
        let mut c = Command::new("/usr/bin/afplay"); c.arg(path); c
    } else if which("ffplay") {
        let mut c = Command::new("ffplay"); c.args(["-nodisp", "-autoexit", "-loglevel", "quiet", "-ss", &start, path]); c
    } else if which("mpv") {
        let mut c = Command::new("mpv"); c.args(["--no-video", "--really-quiet", &format!("--start={start}"), path]); c
    } else { bail!("no audio player found (afplay, ffplay or mpv)") };
    Ok(cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().context("starting audio player")?)
}

pub fn run(a: LyricsArgs) -> Result<()> {
    let src = std::fs::read_to_string(&a.file).with_context(|| format!("reading {}", a.file))?;
    let name = std::path::Path::new(&a.file).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let cues = parse(&a.file, &src);
    if cues.is_empty() { bail!("no timed lyrics found in {} (expected SRT or LRC)", a.file); }
    play(cues, &name, a.audio.as_deref(), &a.play)
}

/// Print cues on the paper in time. `start_at` (from --start) is where the clock begins.
pub fn play(cues: Vec<Cue>, default_title: &str, audio_path: Option<&str>, a: &PlayOpts) -> Result<()> {
    let start_ms = a.start.as_deref().map(|s| parse_time(s).context("bad --start")).transpose()?.unwrap_or(0);
    let cues: Vec<Cue> = cues.into_iter()
        .map(|c| Cue { at_ms: c.at_ms + a.offset_ms, ..c })
        .filter(|c| c.at_ms >= start_ms).collect();
    if cues.is_empty() { bail!("no lyric lines after {}", fmt(start_ms)); }

    let url = base(&a.client);
    let c = http();
    let mut opts = serde_json::json!({ "kind": "text", "size": a.size, "align": a.align, "bold": a.bold, "feed_lines": 0, "line_spacing": 1.15, "margin": 4 });
    if let Some(f) = &a.font { opts["font"] = f.as_str().into(); }
    if a.printer_font { opts["text_mode"] = "printer_font".into(); }
    let send = |text: &str, feed: u8, wait: bool, size: Option<f32>| -> Result<JobInfo> {
        let mut o = opts.clone();
        o["feed_lines"] = feed.into();
        o["title"] = text.lines().next().unwrap_or("♪").chars().take(40).collect::<String>().into();
        if let Some(s) = size { o["size"] = s.into(); o["bold"] = true.into(); }
        let form = reqwest::blocking::multipart::Form::new().text("options", o.to_string()).text("text", text.to_string());
        let job: JobInfo = check(c.post(format!("{url}/api/print?wait={}", wait as u8)).multipart(form).send()?)?.json()?;
        Ok(job)
    };
    let warm = || { let _ = c.get(format!("{url}/api/status?refresh=1")).send(); };

    let stop = Arc::new(AtomicBool::new(false));
    { let stop = stop.clone(); ctrlc::set_handler(move || stop.store(true, Ordering::SeqCst))?; }

    if !a.dry_run {
        // Connect before the clock starts: the first Bluetooth connect can take seconds.
        eprint!("connecting to the printer… ");
        let st: ps_api::PrinterStatus = check(c.get(format!("{url}/api/status?refresh=1")).send()?)?.json()?;
        if st.state != ps_api::PrinterState::Ready { bail!("printer not ready: {:?} — {}", st.state, st.detail); }
        eprintln!("ready");
        if !a.no_title {
            let title = a.title.clone().unwrap_or_else(|| default_title.to_string());
            let mut tl = title.lines();
            let head = format!("♪ {} ♪", tl.next().unwrap_or(""));
            let rest: Vec<&str> = tl.collect();
            send(&if rest.is_empty() { head } else { format!("{head}\n{}", rest.join("\n")) }, 1, true, Some(a.size * 1.2))?;
        }
    }
    let mut audio = match audio_path { Some(p) => Some(spawn_audio(p, start_ms)?), None => None };
    let t0 = Instant::now();
    let now_ms = || start_ms + t0.elapsed().as_millis() as i64;
    eprintln!("▶ {} lines{}{} — Ctrl-C to stop\n", cues.len(), if audio_path.is_some() { " with audio" } else { "" }, if a.dry_run { " (dry run, nothing printed)" } else { "" });

    let mut last_contact = Instant::now();
    let mut printed = 0;
    for cue in &cues {
        let due = cue.at_ms - a.lead_ms as i64;
        while now_ms() < due {
            if stop.load(Ordering::SeqCst) { break; }
            // Keep the Bluetooth link open through long instrumental gaps (the service closes it after 30 s idle).
            if !a.dry_run && last_contact.elapsed() > Duration::from_secs(20) { warm(); last_contact = Instant::now(); }
            let left = (due - now_ms()).clamp(1, 50) as u64;
            std::thread::sleep(Duration::from_millis(left));
        }
        if stop.load(Ordering::SeqCst) { break; }
        let late = now_ms() - due;
        println!("[{}] {}{}", fmt(cue.at_ms), cue.text.replace('\n', " / "), if late > 300 { format!("   (+{late} ms late)") } else { String::new() });
        if !a.dry_run {
            if let Err(e) = send(&cue.text, 0, false, None) { eprintln!("print failed: {e:#}"); break; }
            last_contact = Instant::now();
        }
        printed += 1;
    }
    if stop.load(Ordering::SeqCst) { eprintln!("\n■ stopped"); }
    if let Some(ch) = audio.as_mut() {
        if stop.load(Ordering::SeqCst) { let _ = ch.kill(); } else { let _ = ch.wait(); }
    }
    if !a.dry_run && a.feed > 0 { send("\n", a.feed, true, None)?; }
    eprintln!("{printed}/{} lines {}", cues.len(), if a.dry_run { "shown" } else { "printed" });
    Ok(())
}

