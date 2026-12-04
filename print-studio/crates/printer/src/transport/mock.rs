use super::Transport;
use anyhow::Result;
use std::time::Duration;

/// Fake printer: saves every connection's bytes to a file, answers status queries with "ready".
pub struct Mock { dir: std::path::PathBuf, buf: Vec<u8>, open: bool, pending: Vec<u8> }
impl Mock { pub fn new(dir: std::path::PathBuf) -> Self { Self { dir, buf: vec![], open: false, pending: vec![] } } }
impl Transport for Mock {
    fn connect(&mut self, _t: Duration) -> Result<()> { std::thread::sleep(Duration::from_millis(150)); self.open = true; Ok(()) }
    fn is_connected(&self) -> bool { self.open }
    fn write(&mut self, data: &[u8]) -> Result<()> {
        if data.starts_with(b"\x10\x04") { self.pending.push(0x12); return Ok(()); }
        if data.starts_with(b"\x1dI") { self.pending.extend_from_slice(b"_MOCK\0"); return Ok(()); }
        self.buf.extend_from_slice(data);
        std::thread::sleep(Duration::from_micros(data.len() as u64 * 20)); // ~50 KB/s
        Ok(())
    }
    fn read(&mut self, _w: Duration) -> Result<Vec<u8>> { Ok(std::mem::take(&mut self.pending)) }
    fn close(&mut self) {
        if !self.buf.is_empty() {
            let _ = std::fs::create_dir_all(&self.dir);
            let name = format!("job-{}.bin", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis());
            let _ = std::fs::write(self.dir.join(name), std::mem::take(&mut self.buf));
        }
        self.open = false;
    }
    fn describe(&self) -> String { format!("mock → {}", self.dir.display()) }
}
