use crate::transport::{Backend, Transport};
use ps_api::{JobInfo, JobState, Kind, PrinterState, PrinterStatus, Settings};
use ps_core::escpos;
use std::collections::VecDeque;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 }

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_BACKOFF: [u64; 3] = [0, 2, 5];
const STATUS_TTL_MS: u64 = 15_000; // refresh=1 more often than every 5 s reuses the last answer
const KEEP_JOBS: usize = 100;

pub struct JobRequest {
    pub title: String,
    pub kind: Kind,
    pub payload: Vec<u8>,
    pub copies: u8,
    pub width: u32,
    pub height: u32,
}

enum Cmd {
    Job(u64, JobRequest),
    Status { refresh: bool, reply: mpsc::Sender<PrinterStatus> },
    Settings(Settings),
}

struct Shared { status: PrinterStatus, jobs: VecDeque<JobInfo>, next_id: u64 }

/// Handle to the printer thread. Cheap to clone.
#[derive(Clone)]
pub struct Printer { tx: mpsc::Sender<Cmd>, shared: Arc<Mutex<Shared>> }

impl Printer {
    /// Create the handle and the worker. Run the worker on the main thread
    /// (macOS IOBluetooth delivers RFCOMM events through the main run loop).
    pub fn new(backend: Backend, settings: Settings, history: Vec<JobInfo>) -> (Self, PrinterWorker) {
        let next_id = history.iter().map(|j| j.id).max().unwrap_or(0) + 1;
        let shared = Arc::new(Mutex::new(Shared {
            status: PrinterStatus {
                state: PrinterState::Unknown, detail: "not checked yet".into(), connected: false,
                transport: backend.kind().into(), address: backend.address(), last_seen_ms: None,
                last_connect_ms: None, queue: 0, firmware: None, maker: None,
            },
            jobs: history.into_iter().collect(),
            next_id,
        }));
        let (tx, rx) = mpsc::channel();
        (Printer { tx, shared: shared.clone() }, PrinterWorker { backend, rx, sh: shared, settings })
    }

    /// Convenience for non-macOS or tests: run the worker on its own thread.
    pub fn spawn(backend: Backend, settings: Settings, history: Vec<JobInfo>) -> Self {
        let (p, w) = Self::new(backend, settings, history);
        std::thread::Builder::new().name("printer".into()).spawn(move || w.run()).expect("spawn printer thread");
        p
    }

    /// Queue a job; returns its info immediately.
    pub fn submit(&self, req: JobRequest) -> JobInfo {
        let mut s = self.shared.lock().unwrap();
        let id = s.next_id; s.next_id += 1;
        let info = JobInfo {
            id, title: req.title.clone(), kind: req.kind, state: JobState::Queued, error: None,
            width: req.width, height: req.height, bytes: req.payload.len() as u64, copies: req.copies,
            created_ms: now_ms(), finished_ms: None,
        };
        s.jobs.push_front(info.clone());
        s.jobs.truncate(KEEP_JOBS);
        s.status.queue += 1;
        drop(s);
        let _ = self.tx.send(Cmd::Job(id, req));
        info
    }

    pub fn status(&self, refresh: bool, wait: Duration) -> PrinterStatus {
        let (tx, rx) = mpsc::channel();
        if self.tx.send(Cmd::Status { refresh, reply: tx }).is_ok() {
            if let Ok(s) = rx.recv_timeout(wait) { return s; }
        }
        self.shared.lock().unwrap().status.clone()
    }
    pub fn cached_status(&self) -> PrinterStatus { self.shared.lock().unwrap().status.clone() }
    pub fn jobs(&self) -> Vec<JobInfo> { self.shared.lock().unwrap().jobs.iter().cloned().collect() }
    pub fn job(&self, id: u64) -> Option<JobInfo> { self.shared.lock().unwrap().jobs.iter().find(|j| j.id == id).cloned() }
    pub fn set_settings(&self, s: Settings) { let _ = self.tx.send(Cmd::Settings(s)); }
}

pub struct PrinterWorker { backend: Backend, rx: mpsc::Receiver<Cmd>, sh: Arc<Mutex<Shared>>, settings: Settings }

impl PrinterWorker {
    /// Blocks until every `Printer` handle is dropped.
    pub fn run(self) {
        let transport = match self.backend.open() {
            Ok(t) => t,
            Err(e) => { log::error!("printer backend: {e:#}"); let mut s = self.sh.lock().unwrap(); s.status.state = PrinterState::Unreachable; s.status.detail = format!("{e:#}"); return; }
        };
        Worker { t: transport, rx: self.rx, sh: self.sh, settings: self.settings, queue: VecDeque::new(), last_activity: Instant::now(), status_at: 0, ident_done: false }.run()
    }
}

struct Worker {
    t: Box<dyn Transport>,
    rx: mpsc::Receiver<Cmd>,
    sh: Arc<Mutex<Shared>>,
    settings: Settings,
    queue: VecDeque<(u64, JobRequest)>,
    last_activity: Instant,
    status_at: u64,
    ident_done: bool,
}

impl Worker {
    fn run(mut self) {
        loop {
            match self.rx.recv_timeout(Duration::from_millis(if self.t.is_connected() { 50 } else { 500 })) {
                Ok(cmd) => self.handle(cmd),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => { self.t.close(); return; }
            }
            while let Some((id, job)) = self.queue.pop_front() {
                // Drain status requests that arrived meanwhile without blocking the job.
                self.run_job(id, job);
                while let Ok(cmd) = self.rx.try_recv() { self.handle(cmd); }
            }
            if self.t.is_connected() {
                self.t.idle();
                if self.last_activity.elapsed() > Duration::from_secs(self.settings.idle_secs) {
                    log::info!("idle {}s, closing link", self.settings.idle_secs);
                    self.t.close();
                    self.update(|s| { s.connected = false; });
                }
            }
        }
    }

    fn handle(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Job(id, j) => self.queue.push_back((id, j)),
            Cmd::Settings(s) => self.settings = s,
            Cmd::Status { refresh, reply } => {
                // Only an explicit refresh touches the printer; polling must not keep the link (or the printer) awake.
                if refresh && (self.t.is_connected() || now_ms().saturating_sub(self.status_at) > STATUS_TTL_MS / 3) { self.probe(); }
                let _ = reply.send(self.sh.lock().unwrap().status.clone());
            }
        }
    }

    fn update(&self, f: impl FnOnce(&mut PrinterStatus)) { f(&mut self.sh.lock().unwrap().status); }
    fn set_job(&self, id: u64, f: impl FnOnce(&mut JobInfo)) {
        if let Some(j) = self.sh.lock().unwrap().jobs.iter_mut().find(|j| j.id == id) { f(j); }
    }

    fn ensure_connected(&mut self, attempts: usize) -> anyhow::Result<()> {
        if self.t.is_connected() { return Ok(()); }
        let mut last = None;
        for (i, wait) in RETRY_BACKOFF.iter().take(attempts).enumerate() {
            if *wait > 0 { std::thread::sleep(Duration::from_secs(*wait)); }
            let t0 = Instant::now();
            match self.t.connect(CONNECT_TIMEOUT) {
                Ok(()) => {
                    let ms = t0.elapsed().as_millis() as u64;
                    log::info!("connected in {ms} ms (attempt {})", i + 1);
                    self.last_activity = Instant::now();
                    self.update(|s| { s.connected = true; s.last_connect_ms = Some(ms); });
                    if !self.ident_done { self.identify(); }
                    return Ok(());
                }
                Err(e) => { log::warn!("connect attempt {} failed: {e:#}", i + 1); last = Some(e); }
            }
        }
        let e = last.unwrap_or_else(|| anyhow::anyhow!("not connected"));
        self.update(|s| { s.connected = false; s.state = PrinterState::Unreachable; s.detail = format!("{e:#}"); });
        Err(e)
    }

    fn identify(&mut self) {
        let fw = self.query(escpos::Q_FIRMWARE).and_then(|r| escpos::parse_gs_i(&r));
        let mk = self.query(escpos::Q_MAKER).and_then(|r| escpos::parse_gs_i(&r));
        self.ident_done = fw.is_some();
        self.update(|s| { s.firmware = fw; s.maker = mk; });
    }

    fn query(&mut self, q: &[u8]) -> Option<Vec<u8>> {
        let _ = self.t.read(Duration::ZERO);
        self.t.write(q).ok()?;
        let r = self.t.read(Duration::from_millis(800)).ok()?;
        (!r.is_empty()).then_some(r)
    }

    /// Check DLE EOT 1/4. Returns Err text when the printer cannot print.
    fn check(&mut self) -> Result<(), String> {
        let e1 = self.query(escpos::Q_PRINTER).and_then(|r| r.last().copied());
        let e4 = self.query(escpos::Q_PAPER).and_then(|r| r.last().copied());
        self.status_at = now_ms();
        self.last_activity = Instant::now();
        let (state, detail, res) = match (e1, e4) {
            (None, _) => (PrinterState::Unreachable, "connected but no status reply".to_string(), Err("printer did not answer status query".into())),
            (Some(a), b) if escpos::is_offline(a) || b.map(escpos::is_paper_end).unwrap_or(false) =>
                (PrinterState::Offline, "cover open or out of paper".into(), Err("printer offline: cover open or out of paper".into())),
            _ => (PrinterState::Ready, "paper ok".into(), Ok(())),
        };
        let seen = e1.is_some();
        self.update(|s| { s.state = state; s.detail = detail; if seen { s.last_seen_ms = Some(now_ms()); } });
        res
    }

    fn probe(&mut self) {
        self.status_at = now_ms();
        if self.ensure_connected(1).is_ok() { let _ = self.check(); }
    }

    fn run_job(&mut self, id: u64, job: JobRequest) {
        self.set_job(id, |j| j.state = JobState::Printing);
        self.update(|s| { s.state = PrinterState::Printing; s.detail = format!("printing job {id}"); });
        let res = self.print(&job);
        let fin = now_ms();
        match &res {
            Ok(()) => { log::info!("job {id} done ({} B × {})", job.payload.len(), job.copies); self.set_job(id, |j| { j.state = JobState::Done; j.finished_ms = Some(fin); }); }
            Err(e) => { log::warn!("job {id} failed: {e}"); self.set_job(id, |j| { j.state = JobState::Failed; j.error = Some(e.clone()); j.finished_ms = Some(fin); }); }
        }
        let connected = self.t.is_connected();
        self.update(|s| {
            s.queue = s.queue.saturating_sub(1);
            s.connected = connected;
            if s.state == PrinterState::Printing { s.state = PrinterState::Ready; s.detail = "paper ok".into(); }
        });
        self.last_activity = Instant::now();
    }

    fn print(&mut self, job: &JobRequest) -> Result<(), String> {
        self.ensure_connected(RETRY_BACKOFF.len()).map_err(|e| format!("cannot reach printer: {e:#}"))?;
        if let Err(e) = self.check() {
            // A stale link can answer nothing: reconnect once and re-check.
            if e.contains("did not answer") { self.t.close(); self.ensure_connected(2).map_err(|e| format!("{e:#}"))?; self.check()?; } else { return Err(e); }
        }
        self.update(|s| { s.state = PrinterState::Printing; });
        let t0 = Instant::now();
        for _ in 0..job.copies.max(1) {
            if let Err(e) = self.t.write(&job.payload) {
                self.t.close();
                return Err(format!("link lost while sending: {e:#}"));
            }
        }
        // Let the head finish what is buffered before reporting done.
        let est = Duration::from_millis(ps_core::est_ms(job.height) * job.copies.max(1) as u64);
        while t0.elapsed() < est { self.t.read(Duration::from_millis(100)).ok(); }
        self.update(|s| s.last_seen_ms = Some(now_ms()));
        Ok(())
    }
}
