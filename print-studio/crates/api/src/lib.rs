//! Types shared by the server, the CLI and the Yew web UI.
use serde::{Deserialize, Serialize};

pub mod lyrics;

/// Printable width of the MO-5812 (58 mm paper, 48 mm printable).
pub const PRINT_WIDTH: u32 = 384;
/// Measured physical speed, rows (dots) per second.
pub const ROWS_PER_SEC: f32 = 175.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Kind { #[default] Image, Text, File }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Dither { #[default] FloydSteinberg, Atkinson, Threshold, Ordered }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
    /// Scale to the full 384-dot width.
    #[default] Width,
    /// One source pixel per dot (cropped to 384 if wider).
    Original,
    /// Use `width_dots`.
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Align { #[default] Left, Center, Right }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TextMode {
    /// Drawn as an image: any font/size, exactly as previewed.
    #[default] Rendered,
    /// Sent as CP1252 text using the printer's own font (fast, 32 columns).
    PrinterFont,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct Rect { pub x: u32, pub y: u32, pub w: u32, pub h: u32 }

/// Everything that controls how a job is rendered and printed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct JobOptions {
    pub kind: Kind,
    // ---- image / file ----
    /// Crop rectangle in source pixels (after page rendering, before rotation).
    pub crop: Option<Rect>,
    /// Clockwise rotation in degrees: 0, 90, 180, 270.
    pub rotate: u16,
    pub flip: bool,
    pub fit: Fit,
    pub width_dots: Option<u32>,
    /// -100..100
    pub brightness: f32,
    /// -100..100
    pub contrast: f32,
    /// 0.2..3.0, 1 = neutral
    pub gamma: f32,
    /// 0..1
    pub sharpen: f32,
    /// None = pick from detection (photo → Floyd–Steinberg, document → threshold).
    pub dither: Option<Dither>,
    pub threshold: u8,
    pub invert: bool,
    /// Trim white margins around the content (files).
    pub auto_trim: bool,
    /// Thicken strokes so small text survives (threshold mode).
    pub boost: bool,
    /// Page of a multi-page document, from 1.
    pub page: u32,
    // ---- text ----
    pub text: String,
    pub text_mode: TextMode,
    pub font: String,
    /// Font size in dots (1 dot = 0.125 mm).
    pub size: f32,
    pub align: Align,
    pub bold: bool,
    pub line_spacing: f32,
    /// Side margin in dots.
    pub margin: u32,
    // ---- output ----
    pub feed_lines: u8,
    pub copies: u8,
    pub title: Option<String>,
}

impl Default for JobOptions {
    fn default() -> Self {
        Self {
            kind: Kind::Image, crop: None, rotate: 0, flip: false, fit: Fit::Width, width_dots: None,
            brightness: 0.0, contrast: 0.0, gamma: 1.0, sharpen: 0.0, dither: None, threshold: 150,
            invert: false, auto_trim: true, boost: false, page: 1,
            text: String::new(), text_mode: TextMode::Rendered, font: "sans-serif".into(), size: 26.0,
            align: Align::Left, bold: false, line_spacing: 1.3, margin: 8,
            feed_lines: 3, copies: 1, title: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Detected { Photo, Document, Text, Raw }

/// What the server found out about an uploaded file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UploadInfo {
    pub id: String,
    pub name: String,
    /// Human format name, e.g. "PDF", "JPEG".
    pub format: String,
    pub bytes: u64,
    /// Source raster size in pixels (first/selected page for PDFs; 0 for text/raw).
    pub width: u32,
    pub height: u32,
    pub pages: u32,
    pub detected: Detected,
    /// Content bounds found by auto-trim, in source pixels.
    pub content: Option<Rect>,
    /// For text files: the text content.
    pub text: Option<String>,
    /// Options the server suggests for this file.
    pub suggested: JobOptions,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PreviewRequest {
    pub upload_id: Option<String>,
    pub options: JobOptions,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviewResponse {
    /// 1-bit preview as a PNG data URL, exactly what will be printed (offset applied).
    pub png: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub est_ms: u64,
    pub length_mm: f32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrinterState {
    /// Connected or reachable, paper ok.
    Ready,
    /// Answers but reports offline: cover open or out of paper.
    Offline,
    /// Could not connect.
    Unreachable,
    /// Printing right now.
    Printing,
    /// Not checked yet.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrinterStatus {
    pub state: PrinterState,
    pub detail: String,
    pub connected: bool,
    pub transport: String,
    pub address: String,
    /// Unix ms of the last successful contact.
    pub last_seen_ms: Option<u64>,
    pub last_connect_ms: Option<u64>,
    pub queue: usize,
    pub firmware: Option<String>,
    pub maker: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState { Queued, Printing, Done, Failed }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobInfo {
    pub id: u64,
    pub title: String,
    pub kind: Kind,
    pub state: JobState,
    pub error: Option<String>,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
    pub copies: u8,
    pub created_ms: u64,
    pub finished_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Horizontal shift in dots, positive = to the right.
    pub x_offset: i32,
    /// Seconds to keep the Bluetooth link open after the last job.
    pub idle_secs: u64,
}
impl Default for Settings { fn default() -> Self { Self { x_offset: 0, idle_secs: 30 } } }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub version: String,
    pub hostname: String,
    pub url: String,
    pub settings: Settings,
    pub status: PrinterStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiError { pub error: String }

// ---------------- lyrics playback (web UI) ----------------

/// A song with synced lyrics found on lrclib.net.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricHit {
    pub artist: String,
    pub track: String,
    pub album: Option<String>,
    pub duration_s: Option<f64>,
    /// LRC text with [mm:ss.xx] stamps.
    pub lrc: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricsPlayRequest {
    pub title: String,
    pub cues: Vec<lyrics::Cue>,
    /// Song position when playback starts (the user pressed Start at this point of the song).
    pub start_ms: i64,
    /// Send each line this many ms early (print latency).
    pub lead_ms: u64,
    pub print_title: bool,
    /// Text style (size, font, align, bold, printer font). `text` is ignored.
    pub options: JobOptions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LyricsState { Idle, Playing, Finished, Stopped }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LyricsStatus {
    pub state: LyricsState,
    pub title: String,
    /// Current song position.
    pub position_ms: i64,
    /// Timing correction applied to every line (+ = later).
    pub offset_ms: i64,
    /// Index of the line being shown/printed (last one due), if any.
    pub index: Option<usize>,
    /// Lines already sent to the printer.
    pub printed: usize,
    pub total: usize,
    /// Present with `?full=1`.
    pub lines: Option<Vec<lyrics::Cue>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Nudge { pub delta_ms: i64 }
