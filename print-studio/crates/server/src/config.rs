use ps_api::Settings;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Address to listen on. Keep 127.0.0.1 and expose with `tailscale serve`.
    pub bind: String,
    pub port: u16,
    /// Public URL shown in the UI and used by the CLI on other machines.
    pub public_url: String,
    /// "bluetooth" or "mock".
    pub printer: String,
    pub address: String,
    pub channel: u8,
    pub data_dir: Option<PathBuf>,
    pub settings: Settings,
}

impl Default for Config {
    fn default() -> Self {
        Self { bind: "127.0.0.1".into(), port: 8765, public_url: String::new(), printer: "bluetooth".into(),
               address: String::new(), channel: 1, data_dir: None, settings: Settings::default() }
    }
}

impl Config {
    pub fn dir() -> PathBuf { dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("print-studio") }
    pub fn path() -> PathBuf { std::env::var_os("PRINT_STUDIO_CONFIG").map(PathBuf::from).unwrap_or_else(|| Self::dir().join("config.toml")) }
    pub fn load() -> anyhow::Result<(PathBuf, Config)> {
        let p = Self::path();
        let c = match std::fs::read_to_string(&p) { Ok(s) => toml::from_str(&s)?, Err(_) => Config::default() };
        Ok((p, c))
    }
    pub fn save(&self) -> anyhow::Result<()> {
        let p = Self::path();
        if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
        std::fs::write(p, toml::to_string_pretty(self)?)?;
        Ok(())
    }
    pub fn data_dir(&self) -> PathBuf { self.data_dir.clone().unwrap_or_else(|| Self::dir().join("data")) }
    pub fn local_url(&self) -> String { format!("http://127.0.0.1:{}", self.port) }
}
