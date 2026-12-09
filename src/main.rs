const APP_NAME: &str = "YouTube Playlist Cleaner";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_AUTHOR: &str = "Nattanont Thammarangsie";
const APP_DESCRIPION: &str = "Clean unavailable YouTube videos from your playlists.";

fn main() {
    print_banner();
}

fn print_banner() {
    println!("================================");
    println!("{} v{}", APP_NAME, APP_VERSION);
    println!("================================");
    println!("Author: {}", APP_AUTHOR);
    println!("Description: {}", APP_DESCRIPION);
}
