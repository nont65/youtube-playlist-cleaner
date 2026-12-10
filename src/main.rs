mod cli;

use clap::Parser;
use cli::Cli;

const APP_NAME: &str = "YouTube Playlist Cleaner";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_AUTHOR: &str = "Nattanont Thammarangsie";
const APP_DESCRIPION: &str = "Clean unavailable YouTube videos from your playlists.";

fn main() {
    let cli = Cli::parse();

    print_banner();

    println!("Verbose mode:  {}", cli.verbose);
    println!("Scan all playlists:  {}", cli.all);
    println!("Dry run:  {}", cli.dry_run);
    println!("Limit: {}", cli.limit);

    match &cli.playlist {
        Some(playlist_id) => {
            println!("Playlist ID: {}", playlist_id);
        }
        None => {
            println!("No playlist specified");
        }
    }
}

fn print_banner() {
    println!("================================");
    println!("{} v{}", APP_NAME, APP_VERSION);
    println!("================================");
    println!("Author: {}", APP_AUTHOR);
    println!("Description: {}", APP_DESCRIPION);
}
