use std::{fs::OpenOptions, io::Write};

use anyhow::{Context, Ok, Result};

use crate::{
    cli::{
        CleanArgs,
        ConfigCommands::{self},
        PlaylistArgs, ScanArgs,
    },
    config::{AppConfig, ConfigPaths},
};

pub fn login() -> Result<()> {
    let config = load_config()?;

    println!("Authenticating with Google...");
    println!("Application: {}", config.application_name);

    Ok(())
}

pub fn logout() -> Result<()> {
    println!("Signing out from Google...");

    Ok(())
}

pub fn playlists() -> Result<()> {
    println!("Fetching playlists...");

    Ok(())
}

pub fn scan(args: &ScanArgs) -> Result<()> {
    let config = load_config()?;

    let limit = config.resolve_limit(args.limit);

    println!("Scanning playlists...");

    print_target(&args.target);

    println!("Limit: {}", limit);

    Ok(())
}

pub fn clean(args: &CleanArgs) -> Result<()> {
    let config = load_config()?;

    let limit = config.resolve_limit(args.limit);

    println!("Cleaning playlists...");

    print_target(&args.target);

    println!("Limit: {}", limit);

    if args.is_dry_run() {
        println!("Mode: Dry Run");
        println!("No videos will be deleted.");
    } else {
        println!("Mode: Apply");
        println!("Deletion requires confirmation.");
    }

    Ok(())
}

fn print_target(target: &PlaylistArgs) {
    if target.all {
        println!("Target: All playlists");
    } else if let Some(id) = &target.playlist {
        println!("Target playlist: {}", id);
    }
}

fn load_config() -> Result<AppConfig> {
    let paths = ConfigPaths::resolve()?;

    AppConfig::load(&paths.config_file)
        .context("Failed to load application configuration. Check 'yt-cleaner config path' or run 'yt-cleaner config init' if not initialized")
}

fn config_init() -> Result<()> {
    let paths = ConfigPaths::resolve()?;

    paths.ensure_directory()?;

    let config = AppConfig::default();

    config.validate()?;

    let content =
        serde_json::to_string_pretty(&config).context("Failed to serialize configuration")?;

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&paths.config_file)
        .with_context(|| {
            format!(
                "Cannot initialize configuration: {}",
                paths.config_file.display()
            )
        })?;

    file.write_all(content.as_bytes())
        .context("Failed to write initial configuration")?;

    println!("Configuration initialized successfully");
    println!("Path: {}", paths.config_file.display());

    Ok(())
}

fn config_show() -> Result<()> {
    let paths = ConfigPaths::resolve()?;

    let config = AppConfig::load(&paths.config_file)?;

    let content =
        serde_json::to_string_pretty(&config).context("Failed to format configuration")?;

    println!("{}", content);

    Ok(())
}

fn config_path() -> Result<()> {
    let paths = ConfigPaths::resolve()?;

    println!("Configuration directory: {}", paths.config_dir.display());

    println!("Configuration file: {}", paths.config_file.display());

    println!("Client secret file: {}", paths.client_secret_file.display());

    println!("Token file: {}", paths.token_file.display());

    Ok(())
}

fn config_reset(apply: bool) -> Result<()> {
    let paths = ConfigPaths::resolve()?;

    anyhow::ensure!(
        paths.config_file.try_exists()?,
        "Configuration not found. Run 'yt-cleaner config init' first."
    );

    let config = AppConfig::default();

    if apply {
        config.save(&paths.config_file)?;

        println!("Configuration reset successfully.");
        println!("Path: {}", paths.config_file.display());
    } else {
        let content =
            serde_json::to_string_pretty(&config).context("Failed to format configuration")?;

        println!("Mode: Dry Run");
        println!("{}", content);
        println!("No changes were made.");
        println!("Use --apply to reset configuration");
    }

    Ok(())
}

pub fn config(command: &ConfigCommands) -> Result<()> {
    match command {
        ConfigCommands::Init => config_init(),
        ConfigCommands::Show => config_show(),
        ConfigCommands::Path => config_path(),
        ConfigCommands::Reset { apply } => config_reset(*apply),
    }
}
