//! `print-studio song`: search synced lyrics on LRCLIB, pick a song, print it in time while you play it.
use crate::lyrics::{fmt, parse_lrc, parse_time, play, PlayOpts};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::io::{IsTerminal, Write};

const LRCLIB: &str = "https://lrclib.net/api/search";
const UA: &str = concat!("print-studio/", env!("CARGO_PKG_VERSION"), " (https://github.com/thunderjr/bt-printer-mo5812)");

#[derive(clap::Args)]
pub struct SongArgs {
    /// Search words: artist and/or title. Asked interactively when omitted.
    pub query: Vec<String>,
    /// Pick result N (1-based) without the menu.
    #[arg(long)]
    pub pick: Option<usize>,
    /// Only list the matches, then exit.
    #[arg(long)]
    pub list: bool,
    /// Start printing right away instead of waiting for Enter.
    #[arg(long)]
    pub now: bool,
    /// Also save the synced lyrics to this .lrc file.
    #[arg(long)]
    pub save: Option<String>,
    #[command(flatten)]
    pub play: PlayOpts,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
struct Hit {
    track_name: String,
    artist_name: String,
    #[serde(default)]
    album_name: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

impl Hit {
    fn label(&self) -> String {
        let dur = self.duration.map(|d| fmt((d * 1000.0) as i64)[..5].to_string()).unwrap_or_else(|| "--:--".into());
        let album = self.album_name.as_deref().filter(|a| !a.is_empty() && *a != self.track_name).map(|a| format!("  · {a}")).unwrap_or_default();
        format!("{} — {}  [{dur}]{album}", self.artist_name.trim(), self.track_name.trim())
    }
}

fn search(q: &str) -> Result<Vec<Hit>> {
    search_raw(q)
}

/// Search lrclib.net; only songs with synced lyrics, deduplicated.
pub fn search_hits(q: &str) -> Result<Vec<ps_api::LyricHit>> {
    Ok(search_raw(q)?.into_iter().map(|h| ps_api::LyricHit {
        artist: h.artist_name.trim().to_string(), track: h.track_name.trim().to_string(),
        album: h.album_name.filter(|a| !a.trim().is_empty()), duration_s: h.duration, lrc: h.synced_lyrics.unwrap_or_default(),
    }).collect())
}

fn search_raw(q: &str) -> Result<Vec<Hit>> {
    let c = reqwest::blocking::Client::builder().user_agent(UA).timeout(std::time::Duration::from_secs(20)).build()?;
    let r = c.get(LRCLIB).query(&[("q", q)]).send().context("searching lrclib.net")?;
    if !r.status().is_success() { bail!("lrclib.net returned {}", r.status()); }
    let hits: Vec<Hit> = r.json().context("reading lrclib.net results")?;
    let mut seen = std::collections::HashSet::new();
    Ok(hits.into_iter()
        .filter(|h| !h.instrumental && h.synced_lyrics.as_deref().is_some_and(|l| !l.trim().is_empty()))
        .filter(|h| seen.insert(format!("{}|{}|{}", h.artist_name.to_lowercase(), h.track_name.to_lowercase(), h.duration.unwrap_or(0.0) as i64)))
        .take(25)
        .collect())
}

pub fn run(mut a: SongArgs) -> Result<()> {
    let tty = std::io::stdin().is_terminal();
    let mut query = a.query.join(" ");
    loop {
        if query.trim().is_empty() {
            if !tty { bail!("give a search query, e.g. `print-studio song artist title`"); }
            query = dialoguer::Input::<String>::with_theme(&dialoguer::theme::ColorfulTheme::default())
                .with_prompt("Search song").interact_text()?;
        }
        eprintln!("searching lrclib.net for “{}”…", query.trim());
        let hits = search(query.trim())?;
        if hits.is_empty() {
            eprintln!("no songs with synced lyrics found.");
            if tty && a.pick.is_none() && !a.list { query.clear(); continue; }
            bail!("no synced lyrics for “{}”", query.trim());
        }
        if a.list {
            for (i, h) in hits.iter().enumerate() { println!("{:>2}. {}", i + 1, h.label()); }
            return Ok(());
        }
        let idx = match a.pick {
            Some(n) if n >= 1 && n <= hits.len() => n - 1,
            Some(n) => bail!("--pick {n}: only {} results", hits.len()),
            None if !tty => bail!("{} results; choose one with --pick N (see --list)", hits.len()),
            None => {
                let mut items: Vec<String> = hits.iter().map(Hit::label).collect();
                items.push("↻ search again".into());
                let sel = dialoguer::Select::with_theme(&dialoguer::theme::ColorfulTheme::default())
                    .with_prompt(format!("{} songs with synced lyrics", hits.len()))
                    .items(&items).default(0).max_length(12).interact_opt()?;
                match sel { None => return Ok(()), Some(i) if i == hits.len() => { query.clear(); continue; } Some(i) => i }
            }
        };
        let hit = hits[idx].clone();
        let lrc = hit.synced_lyrics.clone().unwrap_or_default();
        if let Some(path) = &a.save {
            std::fs::write(path, format!("[ar:{}]\n[ti:{}]\n{}", hit.artist_name, hit.track_name, lrc))?;
            eprintln!("saved {path}");
        }
        let cues = parse_lrc(&lrc);
        if cues.is_empty() { bail!("the synced lyrics for this song are empty"); }
        let title = format!("{}\n{}", hit.track_name.trim(), hit.artist_name.trim());
        eprintln!("\n♪ {}", hit.label());
        if !a.now && tty {
            eprint!("Start the song, then press Enter (or type where it is, e.g. 0:12, and Enter): ");
            std::io::stderr().flush().ok();
            let mut line = String::new();
            std::io::stdin().read_line(&mut line)?;
            let t = line.trim();
            if !t.is_empty() {
                parse_time(t).with_context(|| format!("bad position '{t}'"))?;
                a.play.start = Some(t.to_string());
            }
        }
        return play(cues, &title, None, &a.play);
    }
}
