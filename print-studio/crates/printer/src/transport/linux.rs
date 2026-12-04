//! Linux: plain RFCOMM socket (BlueZ). Needs the printer paired once (bluetoothctl pair/trust).
use super::Transport;
use anyhow::{bail, Result};
use std::time::{Duration, Instant};

const AF_BLUETOOTH: libc::c_int = 31;
const BTPROTO_RFCOMM: libc::c_int = 3;

#[repr(C)]
struct SockaddrRc { family: libc::sa_family_t, bdaddr: [u8; 6], channel: u8 }

pub struct LinuxRfcomm { address: String, bdaddr: [u8; 6], channel: u8, fd: Option<libc::c_int> }

impl LinuxRfcomm {
    pub fn new(address: &str, channel: u8) -> Result<Self> {
        let parts: Vec<u8> = address.split([':', '-']).map(|p| u8::from_str_radix(p, 16)).collect::<Result<_, _>>()?;
        if parts.len() != 6 { bail!("bad Bluetooth address {address}"); }
        let mut bdaddr = [0u8; 6];
        for i in 0..6 { bdaddr[i] = parts[5 - i]; } // little-endian on the wire
        Ok(Self { address: address.to_string(), bdaddr, channel, fd: None })
    }
    fn poll(&self, fd: libc::c_int, events: libc::c_short, ms: i32) -> bool {
        let mut p = libc::pollfd { fd, events, revents: 0 };
        unsafe { libc::poll(&mut p, 1, ms) > 0 && (p.revents & events) != 0 }
    }
}

impl Transport for LinuxRfcomm {
    fn connect(&mut self, timeout: Duration) -> Result<()> {
        self.close();
        unsafe {
            let fd = libc::socket(AF_BLUETOOTH, libc::SOCK_STREAM, BTPROTO_RFCOMM);
            if fd < 0 { bail!("socket: {}", std::io::Error::last_os_error()); }
            let flags = libc::fcntl(fd, libc::F_GETFL);
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
            let addr = SockaddrRc { family: AF_BLUETOOTH as _, bdaddr: self.bdaddr, channel: self.channel };
            let r = libc::connect(fd, &addr as *const _ as *const libc::sockaddr, std::mem::size_of::<SockaddrRc>() as _);
            if r < 0 && std::io::Error::last_os_error().raw_os_error() != Some(libc::EINPROGRESS) {
                let e = std::io::Error::last_os_error(); libc::close(fd); bail!("connect: {e}");
            }
            if !self.poll(fd, libc::POLLOUT, timeout.as_millis() as i32) {
                libc::close(fd);
                // A timed-out attempt can leave the ACL link up ("Device or resource busy" next time).
                let _ = std::process::Command::new("bluetoothctl").args(["disconnect", &self.address]).output();
                bail!("connect timed out after {timeout:?}");
            }
            let mut err: libc::c_int = 0;
            let mut len = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
            libc::getsockopt(fd, libc::SOL_SOCKET, libc::SO_ERROR, &mut err as *mut _ as *mut _, &mut len);
            if err != 0 { libc::close(fd); bail!("connect: {}", std::io::Error::from_raw_os_error(err)); }
            libc::fcntl(fd, libc::F_SETFL, flags);
            self.fd = Some(fd);
        }
        Ok(())
    }
    fn is_connected(&self) -> bool { self.fd.is_some() }
    fn write(&mut self, data: &[u8]) -> Result<()> {
        let fd = self.fd.ok_or_else(|| anyhow::anyhow!("not connected"))?;
        let mut off = 0;
        while off < data.len() {
            let n = unsafe { libc::write(fd, data[off..].as_ptr() as *const _, data.len() - off) };
            if n < 0 { let e = std::io::Error::last_os_error(); self.close(); bail!("write: {e}"); }
            off += n as usize;
        }
        Ok(())
    }
    fn read(&mut self, wait: Duration) -> Result<Vec<u8>> {
        let fd = self.fd.ok_or_else(|| anyhow::anyhow!("not connected"))?;
        let t0 = Instant::now();
        let mut out = Vec::new();
        let mut buf = [0u8; 256];
        let mut left = wait;
        while self.poll(fd, libc::POLLIN, left.as_millis() as i32) {
            let n = unsafe { libc::read(fd, buf.as_mut_ptr() as *mut _, buf.len()) };
            if n <= 0 { self.close(); break; }
            out.extend_from_slice(&buf[..n as usize]);
            left = Duration::from_millis(50); // settle
            if t0.elapsed() > wait + Duration::from_millis(200) { break; }
        }
        Ok(out)
    }
    fn close(&mut self) { if let Some(fd) = self.fd.take() { unsafe { libc::close(fd); } } }
    fn describe(&self) -> String { format!("RFCOMM socket {} ch {}", self.address, self.channel) }
}
