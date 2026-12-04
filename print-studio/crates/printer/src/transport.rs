use anyhow::Result;
use std::time::Duration;

#[cfg(target_os = "macos")] mod macos;
#[cfg(target_os = "linux")] mod linux;
mod mock;

/// A byte pipe to the printer. Created and used on the printer thread only (not Send on macOS).
pub trait Transport {
    fn connect(&mut self, timeout: Duration) -> Result<()>;
    fn is_connected(&self) -> bool;
    fn write(&mut self, data: &[u8]) -> Result<()>;
    /// Wait up to `wait` for bytes; returns what arrived (possibly empty).
    fn read(&mut self, wait: Duration) -> Result<Vec<u8>>;
    fn close(&mut self);
    /// Called while idle; lets platform event loops run.
    fn idle(&mut self) {}
    fn describe(&self) -> String;
}

#[derive(Clone, Debug)]
pub enum Backend {
    /// Bluetooth RFCOMM: address like AA:BB:CC:DD:EE:FF, channel (1 for the MO-5812).
    Bluetooth { address: String, channel: u8 },
    /// No printer: payloads are written to this directory.
    Mock { dir: std::path::PathBuf },
}

impl Backend {
    pub fn address(&self) -> String {
        match self { Backend::Bluetooth { address, .. } => address.clone(), Backend::Mock { dir } => dir.display().to_string() }
    }
    pub fn kind(&self) -> &'static str {
        match self { Backend::Bluetooth { .. } => if cfg!(target_os = "macos") { "Bluetooth RFCOMM (IOBluetooth)" } else { "Bluetooth RFCOMM (socket)" }, Backend::Mock { .. } => "mock" }
    }
    pub fn open(&self) -> Result<Box<dyn Transport>> {
        match self {
            Backend::Mock { dir } => Ok(Box::new(mock::Mock::new(dir.clone()))),
            Backend::Bluetooth { address, channel } => {
                #[cfg(target_os = "macos")] { return Ok(Box::new(macos::MacRfcomm::new(address, *channel))); }
                #[cfg(target_os = "linux")] { return Ok(Box::new(linux::LinuxRfcomm::new(address, *channel)?)); }
                #[allow(unreachable_code)] { let _ = (address, channel); anyhow::bail!("Bluetooth is not supported on this OS") }
            }
        }
    }
}
