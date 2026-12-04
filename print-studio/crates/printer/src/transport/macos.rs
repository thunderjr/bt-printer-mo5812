//! macOS: IOBluetooth RFCOMM. No /dev/cu.* port exists for the MO-5812; opening the channel also pairs it.
use super::Transport;
use anyhow::{bail, Result};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, AllocAnyThread};
use objc2_foundation::{NSDate, NSRunLoop, NSString};
use objc2_io_bluetooth::{IOBluetoothDevice, IOBluetoothRFCOMMChannel};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static RX: Mutex<Vec<u8>> = Mutex::new(Vec::new());
static CLOSED: AtomicBool = AtomicBool::new(false);

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "PrintStudioRfcommDelegate"]
    struct Delegate;
    unsafe impl NSObjectProtocol for Delegate {}
    impl Delegate {
        #[unsafe(method(rfcommChannelData:data:length:))]
        fn data(&self, _ch: *mut AnyObject, data: *mut c_void, len: usize) {
            if !data.is_null() && len > 0 {
                let s = unsafe { std::slice::from_raw_parts(data as *const u8, len) };
                RX.lock().unwrap().extend_from_slice(s);
            }
        }
        #[unsafe(method(rfcommChannelClosed:))]
        fn closed(&self, _ch: *mut AnyObject) { CLOSED.store(true, Ordering::SeqCst); }
    }
);

fn pump(secs: f64) {
    NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(secs));
}

pub struct MacRfcomm {
    address: String,
    channel: u8,
    dev: Option<Retained<IOBluetoothDevice>>,
    ch: Option<Retained<IOBluetoothRFCOMMChannel>>,
    delegate: Retained<Delegate>,
}

impl MacRfcomm {
    pub fn new(address: &str, channel: u8) -> Self {
        let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
        Self { address: address.replace(':', "-"), channel, dev: None, ch: None, delegate }
    }
}

impl Transport for MacRfcomm {
    fn connect(&mut self, timeout: Duration) -> Result<()> {
        self.close();
        CLOSED.store(false, Ordering::SeqCst);
        RX.lock().unwrap().clear();
        let t0 = Instant::now();
        let dev = unsafe { IOBluetoothDevice::deviceWithAddressString(Some(&NSString::from_str(&self.address))) }
            .ok_or_else(|| anyhow::anyhow!("bad Bluetooth address {}", self.address))?;
        let mut ch: Option<Retained<IOBluetoothRFCOMMChannel>> = None;
        let st = unsafe { dev.openRFCOMMChannelSync_withChannelID_delegate(Some(&mut ch), self.channel, Some(&self.delegate)) };
        self.dev = Some(dev);
        if st != 0 || ch.is_none() {
            self.close();
            // 0xe00002bc: another client holds the link, or the printer is off/out of range.
            bail!("RFCOMM open failed (IOReturn 0x{:08x})", st as u32);
        }
        let ch = ch.unwrap();
        while !unsafe { ch.isOpen() } && t0.elapsed() < timeout { pump(0.02); }
        let open = unsafe { ch.isOpen() };
        self.ch = Some(ch);
        if !open { self.close(); bail!("RFCOMM channel did not open within {:?}", timeout); }
        Ok(())
    }
    fn is_connected(&self) -> bool {
        !CLOSED.load(Ordering::SeqCst) && self.ch.as_ref().map(|c| unsafe { c.isOpen() }).unwrap_or(false)
    }
    fn write(&mut self, data: &[u8]) -> Result<()> {
        let ch = self.ch.as_ref().ok_or_else(|| anyhow::anyhow!("not connected"))?;
        let mtu = (unsafe { ch.getMTU() } as usize).clamp(16, 1024);
        for chunk in data.chunks(mtu) {
            if CLOSED.load(Ordering::SeqCst) { bail!("link closed by printer"); }
            let mut buf = chunk.to_vec();
            let st = unsafe { ch.writeSync_length(buf.as_mut_ptr() as *mut c_void, buf.len() as u16) };
            if st != 0 { bail!("RFCOMM write failed (IOReturn 0x{:08x})", st as u32); }
        }
        Ok(())
    }
    fn read(&mut self, wait: Duration) -> Result<Vec<u8>> {
        let t0 = Instant::now();
        while RX.lock().unwrap().is_empty() && t0.elapsed() < wait { pump(0.02); }
        pump(0.05);
        Ok(std::mem::take(&mut *RX.lock().unwrap()))
    }
    fn close(&mut self) {
        if let Some(ch) = self.ch.take() { unsafe { ch.closeChannel(); } pump(0.1); }
        if let Some(dev) = self.dev.take() { if unsafe { dev.isConnected() } { unsafe { dev.closeConnection(); } } pump(0.1); }
    }
    fn idle(&mut self) { pump(0.01); }
    fn describe(&self) -> String { format!("IOBluetooth RFCOMM {} ch {}", self.address, self.channel) }
}
