//! ESC/POS byte streams for the MO-5812 (tested: ESC @, ESC a, ESC !, ESC E, ESC d, GS v 0, ESC t, DLE EOT).
use crate::Bitmap;

pub const INIT: &[u8] = b"\x1b@";
/// Leave Chinese (GBK) mode so single-byte code pages apply.
pub const CANCEL_KANJI: &[u8] = b"\x1c.";
/// Rows per GS v 0 band. 24..255 all printed cleanly; flow control paces the sender.
pub const BAND: usize = 128;

pub fn raster_job(bm: &Bitmap, feed: u8) -> Vec<u8> {
    let rows = bm.packed_rows();
    let bpr = rows.first().map(|r| r.len()).unwrap_or(48);
    let mut out = Vec::with_capacity(rows.len() * bpr + 64);
    out.extend_from_slice(INIT);
    for band in rows.chunks(BAND) {
        let n = band.len();
        out.extend_from_slice(&[0x1d, b'v', b'0', 0, (bpr & 0xff) as u8, (bpr >> 8) as u8, (n & 0xff) as u8, (n >> 8) as u8]);
        for r in band { out.extend_from_slice(r); }
    }
    out.extend_from_slice(&feed_cmd(feed));
    out
}

pub fn feed_cmd(lines: u8) -> Vec<u8> { if lines == 0 { vec![] } else { vec![0x1b, b'd', lines] } }

/// Status queries and their parsing.
pub const Q_PRINTER: &[u8] = b"\x10\x04\x01";
pub const Q_PAPER: &[u8] = b"\x10\x04\x04";
pub const Q_FIRMWARE: &[u8] = b"\x1dI\x41";
pub const Q_MAKER: &[u8] = b"\x1dI\x42";

/// `DLE EOT 1` bit 3 = offline (seen with cover open and without paper).
pub fn is_offline(eot1: u8) -> bool { eot1 & 0x08 != 0 }
/// `DLE EOT 4` bits 5–6 = paper end.
pub fn is_paper_end(eot4: u8) -> bool { eot4 & 0x60 == 0x60 }

/// `GS I` replies look like `_2.38\0`.
pub fn parse_gs_i(reply: &[u8]) -> Option<String> {
    let s: String = reply.iter().take_while(|b| **b != 0).map(|b| *b as char).collect();
    let s = s.trim_start_matches('_').trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// Encode text for the printer's CP1252 table (`ESC t 16`). Returns bytes and the chars it could not map.
pub fn cp1252(text: &str) -> (Vec<u8>, Vec<char>) {
    let mut bad = Vec::new();
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        if ch == '\n' { out.push(b'\n'); continue; }
        let mut buf = [0u8; 4];
        let (enc, _, had_err) = encoding_rs::WINDOWS_1252.encode(ch.encode_utf8(&mut buf));
        if had_err || enc.len() != 1 { if !bad.contains(&ch) { bad.push(ch); } out.push(b'?'); } else { out.push(enc[0]); }
    }
    (out, bad)
}
