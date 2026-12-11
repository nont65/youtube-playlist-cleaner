use crate::cli::{CleanArgs, PlaylistArgs, ScanArgs};

pub fn login() {
    println!("Authenticating with Google...");
}

pub fn logout() {
    println!("Signing out from Google...")
}

pub fn playlists() {
    println!("Fetching playlists...");
}

pub fn scan(args: &ScanArgs) {
    println!("Scanning playlists...");

    print_target(&args.target);

    println!("Limit: {}", args.limit);
}

pub fn clean(args: &CleanArgs) {
    println!("Cleaning playlists...");

    print_target(&args.target);

    println!("Limit: {}", args.limit);

    if args.is_dry_run() {
        println!("Mode: Dry Run");
        println!("No videos will be deleted.");
    } else {
        println!("Mode: Apply");
        println!("Deletion requires confirmation.");
    }
}

fn print_target(target: &PlaylistArgs) {
    if target.all {
        println!("Target: All playlists");
    } else if let Some(id) = &target.playlist {
        println!("Target playlist: {}", id);
    }
}
