use crate::config::Config;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, FromRequest, Multipart, Path, Query, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use ps_api::*;
use ps_core::Loaded;
use ps_printer::{Backend, JobRequest, Printer};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(clap::Args)]
pub struct ServeArgs {
    /// Override the port from the config file.
    #[arg(long)]
    port: Option<u16>,
    /// Use a fake printer that writes jobs to the data dir.
    #[arg(long)]
    mock: bool,
}

#[derive(rust_embed::RustEmbed)]
#[folder = "../../web/dist"]
#[allow_missing = true]
struct Web;

struct Upload { name: String, data: Arc<Vec<u8>>, pages: HashMap<u32, Arc<Loaded>>, at: std::time::Instant }

struct App {
    cfg: Mutex<Config>,
    printer: Printer,
    uploads: Mutex<HashMap<String, Upload>>,
    data_dir: PathBuf,
}
type St = Arc<App>;

struct AppError(StatusCode, String);
impl IntoResponse for AppError {
    fn into_response(self) -> Response { (self.0, Json(ApiError { error: self.1 })).into_response() }
}
impl From<anyhow::Error> for AppError { fn from(e: anyhow::Error) -> Self { AppError(StatusCode::BAD_REQUEST, format!("{e:#}")) } }
fn bad(msg: impl Into<String>) -> AppError { AppError(StatusCode::BAD_REQUEST, msg.into()) }
type R<T> = Result<T, AppError>;

pub fn serve(a: ServeArgs) -> anyhow::Result<()> {
    let (path, mut cfg) = Config::load()?;
    if let Some(p) = a.port { cfg.port = p; }
    if a.mock { cfg.printer = "mock".into(); }
    if cfg.printer != "mock" && cfg.address.trim().is_empty() {
        anyhow::bail!("set the printer Bluetooth address (`address = \"AA:BB:CC:DD:EE:FF\"`) in {}", path.display());
    }
    let data_dir = cfg.data_dir();
    std::fs::create_dir_all(data_dir.join("jobs"))?;
    let backend = if cfg.printer == "mock" { Backend::Mock { dir: data_dir.join("mock") } }
                  else { Backend::Bluetooth { address: cfg.address.clone(), channel: cfg.channel } };
    let history: Vec<JobInfo> = std::fs::read(data_dir.join("jobs.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    log::info!("config {} · printer {:?} · data {}", path.display(), backend, data_dir.display());
    let (printer, worker) = Printer::new(backend, cfg.settings.clone(), history);
    std::thread::spawn(ps_core::text::warm_up);
    let app = Arc::new(App { cfg: Mutex::new(cfg.clone()), printer, uploads: Mutex::new(HashMap::new()), data_dir });
    // HTTP on a background thread; the printer worker owns the main thread (IOBluetooth needs its run loop).
    let http = std::thread::Builder::new().name("http".into()).spawn(move || -> anyhow::Result<()> {
    let rt = tokio::runtime::Runtime::new()?;
    rt.block_on(async move {
        tokio::spawn(persist_jobs(app.clone()));
        let api = Router::new()
            .route("/api/info", get(info))
            .route("/api/status", get(status))
            .route("/api/fonts", get(fonts))
            .route("/api/settings", get(get_settings).put(put_settings))
            .route("/api/uploads", post(upload))
            .route("/api/uploads/{id}", get(upload_info))
            .route("/api/uploads/{id}/source", get(upload_source))
            .route("/api/preview", post(preview))
            .route("/api/print", post(print))
            .route("/api/test-page", post(test_page))
            .route("/api/jobs", get(jobs))
            .route("/api/jobs/{id}", get(job))
            .route("/api/jobs/{id}/preview.png", get(job_preview))
            .route("/api/jobs/{id}/reprint", post(reprint))
            .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
            .fallback(static_file)
            .with_state(app.clone());
        let addr = format!("{}:{}", cfg.bind, cfg.port);
        let listener = tokio::net::TcpListener::bind(&addr).await?;
        log::info!("Print Studio on http://{addr}  public: {}", if cfg.public_url.is_empty() { "-" } else { &cfg.public_url });
        axum::serve(listener, api).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await?;
        anyhow::Ok(())
    })
    })?;
    std::thread::spawn(move || {
        let r = http.join();
        match r { Ok(Ok(())) => std::process::exit(0), Ok(Err(e)) => { log::error!("http: {e:#}"); std::process::exit(1) } Err(_) => std::process::exit(1) }
    });
    worker.run();
    Ok(())
}

async fn persist_jobs(app: St) {
    let mut last = String::new();
    loop {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let s = serde_json::to_string(&app.printer.jobs()).unwrap_or_default();
        if s != last { let _ = std::fs::write(app.data_dir.join("jobs.json"), &s); last = s; }
    }
}

fn blocking<T: Send + 'static>(f: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> impl std::future::Future<Output = R<T>> {
    async move { tokio::task::spawn_blocking(f).await.map_err(|e| AppError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?.map_err(AppError::from) }
}

fn hostname() -> String {
    std::process::Command::new("hostname").arg("-s").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

async fn info(State(app): State<St>) -> Json<ServerInfo> {
    let cfg = app.cfg.lock().unwrap().clone();
    Json(ServerInfo { version: env!("CARGO_PKG_VERSION").into(), hostname: hostname(), url: cfg.public_url.clone(), settings: cfg.settings, status: app.printer.cached_status() })
}

#[derive(serde::Deserialize, Default)]
struct StatusQ { refresh: Option<String> }
async fn status(State(app): State<St>, Query(q): Query<StatusQ>) -> Json<PrinterStatus> {
    let refresh = q.refresh.is_some_and(|v| v != "0" && v != "false");
    let p = app.printer.clone();
    let s = tokio::task::spawn_blocking(move || p.status(refresh, Duration::from_secs(if refresh { 25 } else { 2 }))).await.unwrap();
    Json(s)
}

async fn fonts() -> R<Json<Vec<String>>> { Ok(Json(blocking(|| Ok(ps_core::text::families())).await?)) }

async fn get_settings(State(app): State<St>) -> Json<Settings> { Json(app.cfg.lock().unwrap().settings.clone()) }
async fn put_settings(State(app): State<St>, Json(s): Json<Settings>) -> R<Json<Settings>> {
    if s.x_offset.abs() > 64 { return Err(bad("x_offset must be within ±64 dots")); }
    let mut cfg = app.cfg.lock().unwrap();
    cfg.settings = s.clone();
    cfg.save()?;
    app.printer.set_settings(s.clone());
    Ok(Json(s))
}

fn new_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    format!("{:x}", n ^ (std::process::id() as u128) << 64)
}

fn upload_info_of(id: &str, l: &Loaded) -> UploadInfo {
    let (w, h) = l.size();
    let mut sug = JobOptions { kind: if l.detected == Detected::Text { Kind::Text } else { Kind::File }, ..Default::default() };
    match l.detected {
        Detected::Photo => { sug.kind = Kind::Image; sug.dither = Some(Dither::FloydSteinberg); sug.auto_trim = false; }
        Detected::Document => { sug.dither = Some(Dither::Threshold); sug.auto_trim = true; }
        _ => {}
    }
    if let ps_core::Source::Text(t) = &l.source { sug.text = t.clone(); }
    let mut notes = l.notes.clone();
    match l.detected {
        Detected::Photo => notes.push("Photo detected: fitted to the 384-dot line and dithered.".into()),
        Detected::Document => notes.push(format!("Document detected: threshold mode for crisp text{}.", if l.content.is_some() { ", margins trimmed to the content" } else { "" })),
        Detected::Text => notes.push("Text file: printed with the Text tab settings.".into()),
        Detected::Raw => {}
    }
    UploadInfo {
        id: id.into(), name: l.name.clone(), format: l.format.clone(), bytes: l.bytes, width: w, height: h, pages: l.pages,
        detected: l.detected, content: l.content, text: match &l.source { ps_core::Source::Text(t) => Some(t.clone()), _ => None },
        suggested: sug, notes,
    }
}

async fn read_file_field(mp: &mut Multipart) -> R<Option<(String, Vec<u8>)>> {
    while let Some(f) = mp.next_field().await.map_err(|e| bad(e.to_string()))? {
        if f.name() == Some("file") {
            let name = f.file_name().unwrap_or("upload").to_string();
            let data = f.bytes().await.map_err(|e| bad(e.to_string()))?.to_vec();
            return Ok(Some((name, data)));
        }
    }
    Ok(None)
}

fn store_upload(app: &App, name: String, data: Arc<Vec<u8>>, loaded: Arc<Loaded>) -> String {
    let id = new_id();
    let mut ups = app.uploads.lock().unwrap();
    if ups.len() >= 40 {
        if let Some(old) = ups.iter().min_by_key(|(_, u)| u.at).map(|(k, _)| k.clone()) { ups.remove(&old); }
    }
    ups.insert(id.clone(), Upload { name, data, pages: HashMap::from([(loaded.page, loaded)]), at: std::time::Instant::now() });
    id
}

async fn upload(State(app): State<St>, mut mp: Multipart) -> R<Json<UploadInfo>> {
    let (name, data) = read_file_field(&mut mp).await?.ok_or_else(|| bad("multipart field 'file' missing"))?;
    let data = Arc::new(data);
    let (n2, d2) = (name.clone(), data.clone());
    let loaded = Arc::new(blocking(move || ps_core::load::load(&n2, &d2, 1)).await?);
    let id = store_upload(&app, name, data, loaded.clone());
    log::info!("upload {id}: {} {} {:?}", loaded.name, loaded.format, loaded.detected);
    Ok(Json(upload_info_of(&id, &loaded)))
}

async fn loaded_page(app: &St, id: &str, page: u32) -> R<Arc<Loaded>> {
    let (name, data) = {
        let ups = app.uploads.lock().unwrap();
        let u = ups.get(id).ok_or_else(|| AppError(StatusCode::NOT_FOUND, "upload not found (expired?) — upload again".into()))?;
        if let Some(l) = u.pages.get(&page.max(1)) { return Ok(l.clone()); }
        (u.name.clone(), u.data.clone())
    };
    let l = Arc::new(blocking(move || ps_core::load::load(&name, &data, page)).await?);
    if let Some(u) = app.uploads.lock().unwrap().get_mut(id) { u.pages.insert(page.max(1), l.clone()); }
    Ok(l)
}

#[derive(serde::Deserialize, Default)]
struct PageQ { page: Option<u32> }
async fn upload_info(State(app): State<St>, Path(id): Path<String>, Query(q): Query<PageQ>) -> R<Json<UploadInfo>> {
    let l = loaded_page(&app, &id, q.page.unwrap_or(1)).await?;
    Ok(Json(upload_info_of(&id, &l)))
}

/// Source raster for the crop UI (JPEG, at most 1600 px on the long edge).
async fn upload_source(State(app): State<St>, Path(id): Path<String>, Query(q): Query<PageQ>) -> R<Response> {
    let l = loaded_page(&app, &id, q.page.unwrap_or(1)).await?;
    let jpg = blocking(move || {
        let ps_core::Source::Raster(img) = &l.source else { anyhow::bail!("no image for this upload") };
        let img = if img.width().max(img.height()) > 1600 { img.resize(1600, 1600, image::imageops::FilterType::Triangle) } else { img.clone() };
        let rgb = image::DynamicImage::ImageRgb8(flatten(&img));
        let mut out = std::io::Cursor::new(Vec::new());
        rgb.write_to(&mut out, image::ImageFormat::Jpeg)?;
        Ok(out.into_inner())
    }).await?;
    Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "max-age=3600")], jpg).into_response())
}

fn flatten(img: &image::DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y).0; let a = p[3] as f32 / 255.0;
        image::Rgb([0, 1, 2].map(|i| (p[i] as f32 * a + 255.0 * (1.0 - a)) as u8))
    })
}

async fn render_req(app: &St, req: &PreviewRequest) -> R<ps_core::Rendered> {
    let src = match &req.upload_id {
        Some(id) if req.options.kind != Kind::Text => Some(loaded_page(app, id, req.options.page.max(1)).await?),
        _ => None,
    };
    let opts = req.options.clone();
    let off = app.cfg.lock().unwrap().settings.x_offset;
    blocking(move || ps_core::render(src.as_deref(), &opts, off)).await
}

async fn preview(State(app): State<St>, Json(req): Json<PreviewRequest>) -> R<Json<PreviewResponse>> {
    let r = render_req(&app, &req).await?;
    let off = app.cfg.lock().unwrap().settings.x_offset;
    Ok(Json(r.preview(off)?))
}

#[derive(serde::Deserialize, Default)]
struct PrintQ { wait: Option<String> }

/// JSON `PreviewRequest`, or multipart with `file`, `text`, `options` (JSON) and simple fields.
async fn print(State(app): State<St>, Query(q): Query<PrintQ>, headers: HeaderMap, req: Request) -> R<(StatusCode, Json<JobInfo>)> {
    let ct = headers.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let preq = if ct.starts_with("multipart/") {
        let mut mp = Multipart::from_request(req, &()).await.map_err(|e| bad(e.to_string()))?;
        let mut opts = JobOptions::default();
        let mut file: Option<(String, Vec<u8>)> = None;
        let mut simple: Vec<(String, String)> = vec![];
        while let Some(f) = mp.next_field().await.map_err(|e| bad(e.to_string()))? {
            let name = f.name().unwrap_or("").to_string();
            if name == "file" {
                let fname = f.file_name().unwrap_or("upload").to_string();
                file = Some((fname, f.bytes().await.map_err(|e| bad(e.to_string()))?.to_vec()));
            } else {
                let v = f.text().await.map_err(|e| bad(e.to_string()))?;
                if name == "options" { opts = serde_json::from_str(&v).map_err(|e| bad(format!("options: {e}")))?; } else { simple.push((name, v)); }
            }
        }
        apply_simple(&mut opts, &simple)?;
        let upload_id = match file {
            Some((name, data)) => {
                let data = Arc::new(data);
                let (n2, d2, page) = (name.clone(), data.clone(), opts.page);
                let l = Arc::new(blocking(move || ps_core::load::load(&n2, &d2, page)).await?);
                if opts.kind != Kind::Text && l.detected == Detected::Text { opts.kind = Kind::Text; }
                if opts.title.is_none() { opts.title = Some(name.clone()); }
                Some(store_upload(&app, name, data, l))
            }
            None => { if opts.text.is_empty() { return Err(bad("send a 'file' or 'text' field")); } opts.kind = Kind::Text; None }
        };
        PreviewRequest { upload_id, options: opts }
    } else {
        let body = axum::body::to_bytes(req.into_body(), 64 * 1024 * 1024).await.map_err(|e| bad(e.to_string()))?;
        serde_json::from_slice::<PreviewRequest>(&body).map_err(|e| bad(format!("json: {e}")))?
    };
    let job = submit(&app, &preq).await?;
    let wait = q.wait.is_some_and(|v| v != "0" && v != "false");
    if wait {
        for _ in 0..600 {
            if let Some(j) = app.printer.job(job.id) { if matches!(j.state, JobState::Done | JobState::Failed) { return Ok((StatusCode::OK, Json(j))); } }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
    Ok((StatusCode::ACCEPTED, Json(job)))
}

fn apply_simple(o: &mut JobOptions, kv: &[(String, String)]) -> R<()> {
    fn p<T: std::str::FromStr>(k: &str, v: &str) -> R<T> { v.trim().parse().map_err(|_| bad(format!("bad value for {k}: {v}"))) }
    let yes = |v: &str| matches!(v.trim(), "1" | "true" | "yes" | "on");
    for (k, v) in kv {
        match k.as_str() {
            "text" => { o.text = v.clone(); if o.kind == Kind::Image { o.kind = Kind::Text; } }
            "kind" | "mode" => o.kind = match v.as_str() { "text" => Kind::Text, "image" => Kind::Image, _ => Kind::File },
            "fit" => o.fit = match v.as_str() { "original" => Fit::Original, "custom" => Fit::Custom, _ => Fit::Width },
            "width" | "width_dots" => { o.width_dots = Some(p(k, v)?); o.fit = Fit::Custom; }
            "dither" => o.dither = Some(match v.as_str() { "atkinson" => Dither::Atkinson, "threshold" | "none" => Dither::Threshold, "ordered" | "halftone" => Dither::Ordered, _ => Dither::FloydSteinberg }),
            "threshold" => o.threshold = p(k, v)?,
            "brightness" => o.brightness = p(k, v)?,
            "contrast" => o.contrast = p(k, v)?,
            "gamma" => o.gamma = p(k, v)?,
            "sharpen" => o.sharpen = p(k, v)?,
            "rotate" => o.rotate = p(k, v)?,
            "flip" => o.flip = yes(v),
            "invert" => o.invert = yes(v),
            "trim" | "auto_trim" => o.auto_trim = yes(v),
            "boost" => o.boost = yes(v),
            "page" => o.page = p(k, v)?,
            "size" => o.size = p(k, v)?,
            "font" => o.font = v.clone(),
            "bold" => o.bold = yes(v),
            "align" => o.align = match v.as_str() { "center" => Align::Center, "right" => Align::Right, _ => Align::Left },
            "printer_font" => if yes(v) { o.text_mode = TextMode::PrinterFont },
            "margin" => o.margin = p(k, v)?,
            "line_spacing" => o.line_spacing = p(k, v)?,
            "feed" | "feed_lines" => o.feed_lines = p(k, v)?,
            "copies" => o.copies = p(k, v)?,
            "title" => o.title = Some(v.clone()),
            other => return Err(bad(format!("unknown field '{other}'"))),
        }
    }
    Ok(())
}

async fn submit(app: &St, req: &PreviewRequest) -> R<JobInfo> {
    if req.options.copies > 20 { return Err(bad("copies must be 1–20")); }
    let r = render_req(app, req).await?;
    let title = req.options.title.clone().unwrap_or_else(|| match req.options.kind {
        Kind::Text => req.options.text.lines().find(|l| !l.trim().is_empty()).unwrap_or("text").trim_start_matches('#').trim().chars().take(40).collect(),
        _ => req.upload_id.as_ref().and_then(|id| app.uploads.lock().unwrap().get(id).map(|u| u.name.clone())).unwrap_or_else(|| "image".into()),
    });
    let job = app.printer.submit(JobRequest {
        title, kind: req.options.kind, payload: r.payload.clone(), copies: req.options.copies.max(1),
        width: r.bitmap.width, height: r.bitmap.height,
    });
    let dir = app.data_dir.join("jobs");
    let (png, bin, id) = (r.bitmap.to_png().map_err(AppError::from)?, r.payload, job.id);
    let _ = std::fs::write(dir.join(format!("{id}.png")), png);
    let _ = std::fs::write(dir.join(format!("{id}.bin")), bin);
    log::info!("job {} queued: {:?} {}x{} {} B", job.id, job.title, job.width, job.height, job.bytes);
    Ok(job)
}

async fn test_page(State(app): State<St>) -> R<(StatusCode, Json<JobInfo>)> {
    let off = app.cfg.lock().unwrap().settings.x_offset;
    let r = blocking(move || ps_core::test_page(off, 3)).await?;
    let job = app.printer.submit(JobRequest { title: "Test page".into(), kind: Kind::Image, payload: r.payload, copies: 1, width: r.bitmap.width, height: r.bitmap.height });
    let _ = std::fs::write(app.data_dir.join("jobs").join(format!("{}.png", job.id)), r.bitmap.to_png().map_err(AppError::from)?);
    Ok((StatusCode::ACCEPTED, Json(job)))
}

async fn jobs(State(app): State<St>) -> Json<Vec<JobInfo>> { Json(app.printer.jobs()) }
async fn job(State(app): State<St>, Path(id): Path<u64>) -> R<Json<JobInfo>> {
    app.printer.job(id).map(Json).ok_or_else(|| AppError(StatusCode::NOT_FOUND, "no such job".into()))
}
async fn job_preview(State(app): State<St>, Path(id): Path<u64>) -> R<Response> {
    let b = std::fs::read(app.data_dir.join("jobs").join(format!("{id}.png"))).map_err(|_| AppError(StatusCode::NOT_FOUND, "no preview".into()))?;
    Ok(([(header::CONTENT_TYPE, "image/png"), (header::CACHE_CONTROL, "max-age=86400")], b).into_response())
}
async fn reprint(State(app): State<St>, Path(id): Path<u64>) -> R<(StatusCode, Json<JobInfo>)> {
    let old = app.printer.job(id).ok_or_else(|| AppError(StatusCode::NOT_FOUND, "no such job".into()))?;
    let payload = std::fs::read(app.data_dir.join("jobs").join(format!("{id}.bin"))).map_err(|_| bad("job data no longer available"))?;
    let job = app.printer.submit(JobRequest { title: old.title, kind: old.kind, payload, copies: old.copies, width: old.width, height: old.height });
    let _ = std::fs::copy(app.data_dir.join("jobs").join(format!("{id}.png")), app.data_dir.join("jobs").join(format!("{}.png", job.id)));
    let _ = std::fs::copy(app.data_dir.join("jobs").join(format!("{id}.bin")), app.data_dir.join("jobs").join(format!("{}.bin", job.id)));
    Ok((StatusCode::ACCEPTED, Json(job)))
}

async fn static_file(uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    match Web::get(path).or_else(|| if path.starts_with("api/") { None } else { Web::get("index.html") }) {
        Some(f) => {
            let mime = mime_guess::from_path(if Web::get(path).is_some() { path } else { "index.html" }).first_or_octet_stream();
            let cache = if path.ends_with(".html") || !path.contains('.') { "no-cache" } else { "max-age=31536000, immutable" };
            Response::builder().header(header::CONTENT_TYPE, mime.as_ref()).header(header::CACHE_CONTROL, cache).body(Body::from(f.data.into_owned())).unwrap()
        }
        None => (StatusCode::NOT_FOUND, "not found").into_response(),
    }
}
