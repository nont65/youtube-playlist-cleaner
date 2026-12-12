mod auth;
mod cli;
mod commands;
mod config;

use std::process::ExitCode;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {:#}", err);

            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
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
        Commands::Config(command) => commands::config(command),
        Commands::Auth(command) => commands::auth(command),
    }
}
