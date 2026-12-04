//! Timed lyrics: SRT/LRC parsing shared by the CLI, the server and the web UI.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue { pub at_ms: i64, pub text: String }

fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let (mut angle, mut brace) = (false, false);
    for ch in s.chars() {
        match ch {
            '<' => angle = true, '>' if angle => angle = false,
            '{' => brace = true, '}' if brace => brace = false,
            _ if !angle && !brace => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// "HH:MM:SS,mmm", "MM:SS.xx", "90.5" → ms
pub fn parse_time(s: &str) -> Option<i64> {
    let s = s.trim().replace(',', ".");
    let parts: Vec<&str> = s.split(':').collect();
    let secs: f64 = parts.last()?.parse().ok()?;
    let mut total = secs;
    let mut mult = 60.0;
    for p in parts.iter().rev().skip(1) { total += p.trim().parse::<f64>().ok()? * mult; mult *= 60.0; }
    Some((total * 1000.0).round() as i64)
}

pub fn parse_srt(src: &str) -> Vec<Cue> {
    let src = src.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut cues = Vec::new();
    for block in src.split("\n\n") {
        let mut lines = block.lines().map(str::trim).filter(|l| !l.is_empty()).peekable();
        if lines.peek().is_some_and(|l| l.chars().all(|c| c.is_ascii_digit())) { lines.next(); }
        let Some(timing) = lines.next() else { continue };
        let Some((start, _)) = timing.split_once("-->") else { continue };
        let Some(at_ms) = parse_time(start) else { continue };
        let text = lines.map(strip_tags).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
        if !text.is_empty() { cues.push(Cue { at_ms, text }); }
    }
    cues.sort_by_key(|c| c.at_ms);
    cues
}

pub fn parse_lrc(src: &str) -> Vec<Cue> {
    let mut cues = Vec::new();
    let mut offset = 0i64;
    for line in src.trim_start_matches('\u{feff}').lines() {
        let mut rest = line.trim();
        let mut stamps = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            let tag = &r[..end];
            if let Some(v) = tag.strip_prefix("offset:") { offset = v.trim().parse().unwrap_or(0); }
            else if let Some(t) = parse_time(tag) { stamps.push(t); }
            rest = r[end + 1..].trim();
        }
        // Enhanced LRC word timings <mm:ss.xx> are dropped.
        let text = strip_tags(rest);
        for t in stamps { if !text.is_empty() { cues.push(Cue { at_ms: t, text: text.clone() }); } }
    }
    // LRC offset: positive = lyrics appear sooner.
    for c in &mut cues { c.at_ms -= offset; }
    cues.sort_by_key(|c| c.at_ms);
    cues
}

pub fn parse(name: &str, src: &str) -> Vec<Cue> {
    if name.to_ascii_lowercase().ends_with(".lrc") || (!src.contains("-->") && src.contains("[")) { parse_lrc(src) } else { parse_srt(src) }
}


/// "mm:ss.d"
pub fn fmt(ms: i64) -> String { let ms = ms.max(0); format!("{:02}:{:02}.{}", ms / 60000, ms / 1000 % 60, ms % 1000 / 100) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn srt_and_lrc() {
        let srt = "1\r\n00:00:01,500 --> 00:00:03,000\r\n<i>Hello</i>\r\nworld\r\n\r\n2\r\n00:01:02,000 --> 00:01:04,000\r\n{\\an8}Again\r\n";
        assert_eq!(parse("a.srt", srt), vec![Cue { at_ms: 1500, text: "Hello\nworld".into() }, Cue { at_ms: 62000, text: "Again".into() }]);
        let lrc = "[ti:Song]\n[offset:500]\n[00:01.00][00:05.50]Chorus\n[00:03.20]Verse <00:03.50>word\n";
        let c = parse("a.lrc", lrc);
        assert_eq!(c.iter().map(|c| c.at_ms).collect::<Vec<_>>(), vec![500, 2700, 5000]);
        assert_eq!(c[1].text, "Verse word");
        assert_eq!(parse_time("1:30"), Some(90000));
    }
}
