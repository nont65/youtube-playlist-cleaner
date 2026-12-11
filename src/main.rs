mod cli;
mod commands;

use clap::Parser;
use cli::{Cli, Commands};

fn main() {
    let cli = Cli::parse();

    if cli.verbose {
        println!("Verbose mode enabled");
    }

    match &cli.command {
        Commands::Login => commands::login(),
        Commands::Logout => commands::logout(),
        Commands::Playlists => commands::playlists(),
        Commands::Scan(args) => commands::scan(args),
        Commands::Clean(args) => commands::clean(args),
    }
}
