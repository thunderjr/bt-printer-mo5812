mod cli;
mod config;
mod lyrics;
pub mod song;
mod server;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "print-studio", version, about = "Print images, text and files on the MO-5812 thermal printer")]
struct Args {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the service (web UI + API).
    Serve(server::ServeArgs),
    /// Print a file, text, or stdin through the running service.
    Print(cli::PrintArgs),
    /// Show printer status.
    Status(cli::ClientArgs),
    /// List recent jobs.
    Jobs(cli::ClientArgs),
    /// Print the calibration page.
    TestPage(cli::ClientArgs),
    /// Render locally to a PNG (no service, no printer).
    Render(cli::RenderArgs),
    /// Print song lyrics (SRT or LRC) in time, optionally playing the audio.
    Lyrics(lyrics::LyricsArgs),
    /// Search a song's synced lyrics (lrclib.net), pick it, and print it in time while you play it.
    Song(song::SongArgs),
    /// Show the config file path and contents.
    Config,
}

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info,tower=warn,hyper=warn,reqwest=warn")).format_timestamp_secs().init();
    match Args::parse().cmd {
        Cmd::Serve(a) => server::serve(a),
        Cmd::Print(a) => cli::print(a),
        Cmd::Status(a) => cli::status(a),
        Cmd::Jobs(a) => cli::jobs(a),
        Cmd::TestPage(a) => cli::test_page(a),
        Cmd::Render(a) => cli::render(a),
        Cmd::Lyrics(a) => lyrics::run(a),
        Cmd::Song(a) => song::run(a),
        Cmd::Config => { let (p, c) = config::Config::load()?; println!("# {}\n{}", p.display(), toml::to_string_pretty(&c)?); Ok(()) }
    }
}
