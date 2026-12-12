use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "yt-cleaner",
    version,
    about = "Clean unavailable videos from YouTube playlists"
)]
pub struct Cli {
    /// Enable verbose output
    #[arg(short, long, global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Authenticate with Google
    Login(LoginArgs),

    /// Sign out from Google
    Logout,

    /// List all YouTube playlists
    Playlists,

    /// Scan playlists for unavaliable videos
    Scan(ScanArgs),

    /// Remove available videos from playlists
    Clean(CleanArgs),

    /// Manage application configuration
    #[command(subcommand)]
    Config(ConfigCommands),

    /// Manage OAuth authentication
    #[command(subcommand)]
    Auth(AuthCommands),
}

#[derive(Debug, Args)]
pub struct LoginArgs {
    /// Maximum time to wait for Google authorization in seconds
    #[arg(long, default_value_t = 180, value_parser = clap::value_parser!(u64).range(1..))]
    pub timeout: u64,

    /// Print the authorization URL without opening a browser
    #[arg(long)]
    pub no_browser: bool,
}

#[derive(Debug, Args)]
#[group(required = true, multiple = false)]
pub struct PlaylistArgs {
    /// Target YouTube playlist ID
    #[arg(short, long)]
    pub playlist: Option<String>,

    /// Target all playlists
    #[arg(short, long)]
    pub all: bool,
}

#[derive(Debug, Args)]
pub struct ScanArgs {
    #[command(flatten)]
    pub target: PlaylistArgs,

    /// Maximum number of items to scan
    #[arg(short, long, value_parser = clap::value_parser!(u32).range(1..))]
    pub limit: Option<u32>,
}
#[derive(Debug, Args)]
pub struct CleanArgs {
    #[command(flatten)]
    pub target: PlaylistArgs,

    /// Maximum number of items to scan
    #[arg(short, long, value_parser = clap::value_parser!(u32).range(1..))]
    pub limit: Option<u32>,

    /// Preview changes without deleting videos
    #[arg(long, conflicts_with = "apply")]
    pub dry_run: bool,

    /// Apply changes after confirmation
    #[arg(long)]
    pub apply: bool,
}

impl CleanArgs {
    pub fn is_dry_run(&self) -> bool {
        !self.apply
    }
}

#[derive(Debug, Subcommand)]
pub enum ConfigCommands {
    /// Initialize configuration file
    Init,

    /// Display current configuraion
    Show,

    /// Display configuration paths
    Path,

    // Reset configuration
    Reset {
        /// Apply configuration reset
        #[arg(long)]
        apply: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum AuthCommands {
    /// Display OAuth configuration status
    Status,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn should_parse_login_command() {
        let cli =
            Cli::try_parse_from(["yt-cleaner", "login"]).expect("Failed to parse login command");

        match cli.command {
            Commands::Login(args) => {
                assert_eq!(args.timeout, 180);
                assert!(!args.no_browser);
            }
            _ => panic!("Expected login command"),
        }
    }

    #[test]
    fn should_parse_global_verbose() {
        // Arrange
        let test_cases = [
            ["yt-cleaner", "--verbose", "login"],
            ["yt-cleaner", "login", "--verbose"],
        ];

        // Act
        for args in test_cases {
            let cli = Cli::try_parse_from(args).expect("Expected to parse global verbose");

            // Assert
            assert!(cli.verbose);

            match cli.command {
                Commands::Login(args) => {
                    assert_eq!(args.timeout, 180);
                    assert!(!args.no_browser);
                }
                _ => panic!("Expected login command"),
            }
        }
    }

    #[test]
    fn should_parse_login_with_custom_timeout() {
        // Arrange & Act
        let cli = Cli::try_parse_from(["yt-cleaner", "login", "--timeout", "300"])
            .expect("Failed to parse login command");

        // Assert
        match cli.command {
            Commands::Login(args) => {
                assert_eq!(args.timeout, 300);
                assert!(!args.no_browser);
            }

            _ => panic!("Expected login command"),
        }
    }

    #[test]
    fn should_reject_zero_login_timeout() {
        let result = Cli::try_parse_from(["yt-cleaner", "login", "--timeout", "0"]);

        assert!(result.is_err());
    }

    #[test]
    fn should_reject_invalid_login_timeout() {
        // Arrange & Act
        let result = Cli::try_parse_from(["yt-cleaner", "login", "--timeout", "abc"]);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_reject_negative_login_timeout() {
        // Arrange & Act
        let result = Cli::try_parse_from(["yt-cleaner", "login", "--timeout=-1"]);

        // Assert
        assert!(result.is_err());
    }

    #[test]
    fn should_parse_logout_command() {
        let cli =
            Cli::try_parse_from(["yt-cleaner", "logout"]).expect("Failed to parse logout command");

        assert!(matches!(cli.command, Commands::Logout));
    }

    #[test]
    pub fn should_parse_playlists_command() {
        let cli = Cli::try_parse_from(["yt-cleaner", "playlists"])
            .expect("Failed to parse playlists command");

        assert!(matches!(cli.command, Commands::Playlists));
    }

    #[test]
    fn should_parse_scan_playlist() {
        let cli = Cli::try_parse_from(["yt-cleaner", "scan", "--playlist", "PL123"])
            .expect("Failed to parse scan command");

        match cli.command {
            Commands::Scan(args) => {
                assert_eq!(args.target.playlist.as_deref(), Some("PL123"));

                assert!(!args.target.all);
                assert_eq!(args.limit, None);
            }
            _ => panic!("Expected Scan command"),
        }
    }

    #[test]
    pub fn should_reject_zero_limit() {
        let args = ["yt-cleaner", "scan", "--all", "--limit", "0"];

        let result = Cli::try_parse_from(args);

        let error = result.expect_err("Expected missing target to fail");

        assert_eq!(error.kind(), ErrorKind::ValueValidation);
    }

    #[test]
    pub fn should_reject_invalid_limit() {
        let result = Cli::try_parse_from(["yt-cleaner", "scan", "--all", "--limit", "abc"]);

        let error = result.expect_err("Expected missing target to fail");

        assert_eq!(error.kind(), ErrorKind::ValueValidation);
    }

    #[test]
    fn should_parse_scan_all() {
        let cli = Cli::try_parse_from(["yt-cleaner", "scan", "--all", "--limit", "100"])
            .expect("Failed to parse scan all command");

        match cli.command {
            Commands::Scan(args) => {
                assert!(args.target.all);
                assert!(args.target.playlist.is_none());
                assert_eq!(args.limit, Some(100));
            }
            _ => panic!("Expected Scan command"),
        }
    }

    #[test]
    fn should_reject_missing_target() {
        let result = Cli::try_parse_from(["yt-cleaner", "scan"]);

        let error = result.expect_err("Expected missing target to fail");

        assert_eq!(error.kind(), ErrorKind::MissingRequiredArgument);
    }

    #[test]
    fn should_reject_conflicting_targets() {
        let result = Cli::try_parse_from(["yt-cleaner", "scan", "--all", "--playlist", "PL123"]);

        let error = result.expect_err("Expected conflicting target to fail");

        assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
    }

    #[test]
    fn should_default_clean_to_dry_run() {
        let cli = Cli::try_parse_from(["yt-cleaner", "clean", "--all"])
            .expect("Failed to parse clean command");

        match cli.command {
            Commands::Clean(args) => {
                assert!(!args.apply);
                assert!(args.is_dry_run());
            }
            _ => panic!("Expected Clean command"),
        }
    }

    #[test]
    pub fn should_parse_explicit_dry_run() {
        let cli = Cli::try_parse_from(["yt-cleaner", "clean", "--all", "--dry-run"])
            .expect("Failed to parse explicit dry run");

        match cli.command {
            Commands::Clean(args) => {
                assert!(args.dry_run);
                assert!(!args.apply);
                assert!(args.is_dry_run());
            }
            _ => panic!("Expected Clean command"),
        }
    }

    #[test]
    fn should_parse_clean_apply_mode() {
        let cli = Cli::try_parse_from(["yt-cleaner", "clean", "--all", "--apply"])
            .expect("Failed to parse apply mode");

        match cli.command {
            Commands::Clean(args) => {
                assert!(args.apply);
                assert!(!args.is_dry_run());
            }
            _ => panic!("Expected Clean command"),
        }
    }

    #[test]
    fn should_reject_conflicting_clean_modes() {
        let result = Cli::try_parse_from(["yt-cleaner", "clean", "--all", "--apply", "--dry-run"]);

        let error = result.expect_err("Expected conflicting modes to fail");

        assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
    }

    #[test]
    fn should_parse_config_init() {
        let args = ["yt-cleaner", "config", "init"];

        let cli = Cli::try_parse_from(args).expect("Failed to parse config init");

        assert!(matches!(
            cli.command,
            Commands::Config(ConfigCommands::Init)
        ));
    }

    #[test]
    fn should_parse_config_show() {
        let args = ["yt-cleaner", "config", "show"];

        let cli = Cli::try_parse_from(args).expect("Failed to parse config show");

        assert!(matches!(
            cli.command,
            Commands::Config(ConfigCommands::Show)
        ));
    }

    #[test]
    fn should_parse_config_path() {
        let args = ["yt-cleaner", "config", "path"];

        let cli = Cli::try_parse_from(args).expect("Failed to parse config path");

        assert!(matches!(
            cli.command,
            Commands::Config(ConfigCommands::Path)
        ));
    }

    #[test]
    fn should_parse_clean_without_limit() {
        let cli = Cli::try_parse_from(["yt-cleaner", "clean", "--all"])
            .expect("Failed to parse clean command");

        match cli.command {
            Commands::Clean(args) => {
                assert_eq!(args.limit, None);
                assert!(args.is_dry_run());
            }
            _ => panic!("Expected Clean command"),
        }
    }

    #[test]
    fn should_parse_clean_with_custom_limit() {
        let cli = Cli::try_parse_from(["yt-cleaner", "clean", "--all", "--limit", "200"])
            .expect("Failed to parse clean command");

        match cli.command {
            Commands::Clean(args) => {
                assert_eq!(args.limit, Some(200));
                assert!(args.is_dry_run());
            }
            _ => panic!("Expected Clean command"),
        }
    }

    #[test]
    fn should_parse_auth_status_command() {
        let args = ["yt-cleaner", "auth", "status"];

        let cli = Cli::try_parse_from(args).expect("Failed to parse auth status command");

        assert!(matches!(cli.command, Commands::Auth(AuthCommands::Status)));
    }

    #[test]
    fn should_reject_missing_auth_subcommand() {
        let args = ["yt-cleaner", "auth"];

        let error = Cli::try_parse_from(args).expect_err("Expected missing auth subcommand error");

        assert_eq!(
            error.kind(),
            ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand,
        );
    }

    #[test]
    fn should_parse_login_without_browser() {
        let cli = Cli::try_parse_from(["yt-cleaner", "login", "--no-browser"])
            .expect("Failed to parse login command");

        match cli.command {
            Commands::Login(args) => {
                assert_eq!(args.timeout, 180);
                assert!(args.no_browser);
            }

            _ => panic!("Expected login command"),
        }
    }

    #[test]
    fn should_parse_login_with_timeout_and_no_browser() {
        let cli = Cli::try_parse_from(["yt-cleaner", "login", "--timeout", "300", "--no-browser"])
            .expect("Failed to parse login command");

        match cli.command {
            Commands::Login(args) => {
                assert_eq!(args.timeout, 300);
                assert!(args.no_browser);
            }

            _ => panic!("Expected login command"),
        }
    }
}
