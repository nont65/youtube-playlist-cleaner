mod auth;
mod callback;
mod cli;
mod commands;
mod config;
mod oauth;
mod token;

use std::process::ExitCode;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Commands};

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {:#}", err);

            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<()> {
    let cli = Cli::parse();

    if cli.verbose {
        println!("Verbose mode enabled");
    }

    match &cli.command {
        Commands::Login(args) => commands::login(args).await,
        Commands::Logout => commands::logout(),
        Commands::Playlists => commands::playlists(),
        Commands::Scan(args) => commands::scan(args),
        Commands::Clean(args) => commands::clean(args),
        Commands::Config(command) => commands::config(command),
        Commands::Auth(command) => commands::auth(command),
    }
}
