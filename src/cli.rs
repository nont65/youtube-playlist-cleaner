use clap::Parser;

#[derive(Debug, Parser)]
#[command(
    name = "yt-cleaner",
    version,
    about = "Clean unavailable videos from YouTube playlists"
)]
pub struct Cli {
    // Enable verbose output
    #[arg(short, long)]
    pub verbose: bool,

    // Target YouTube playlist ID
    #[arg(short, long, conflicts_with = "all")]
    pub playlist: Option<String>,

    // Scan all playlists
    #[arg(short, long)]
    pub all: bool,

    // Preview changes without deleting videos
    #[arg(long)]
    pub dry_run: bool,

    // Maximum number of items to scan
    #[arg(short, long, default_value_t = 50)]
    pub limit: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn should_parse_default_arguments() {
        let cli = Cli::try_parse_from(["yt-cleaner"]).expect("Failed to parse default arguments");

        assert!(!cli.verbose);
        assert!(!cli.all);
        assert!(!cli.dry_run);
        assert!(cli.playlist.is_none());
    }

    #[test]
    fn should_parse_playlist_argument() {
        let cli = Cli::try_parse_from(["yt-cleaner", "--playlist", "PL123"])
            .expect("Failed to parse playlist argument");

        assert_eq!(cli.playlist.as_deref(), Some("PL123"));
    }

    #[test]
    fn should_reject_conflicting_arguments() {
        let result = Cli::try_parse_from(["yt-cleaner", "--playlist", "PL123", "--all"]);

        let error = result.expect_err("Expected conflicting arguments to fail");

        assert_eq!(error.kind(), ErrorKind::ArgumentConflict);
    }

    #[test]
    fn should_use_default_limit() {
        let cli = Cli::try_parse_from(["yt-cleaner"]).expect("Failed to parse default arguments");

        assert_eq!(cli.limit, 50);
    }

    #[test]
    fn should_parse_custom_limit() {
        let cli = Cli::try_parse_from(["yt-cleaner", "--limit", "100"])
            .expect("Failed to get limit equals 100");

        assert_eq!(cli.limit, 100);
    }

    #[test]
    fn should_reject_invalid_limit() {
        let result = Cli::try_parse_from(["yt-cleaner", "--limit", "abc"]);

        let error = result.expect_err("Expected invalid limit to fail");

        assert_eq!(error.kind(), ErrorKind::ValueValidation);
    }
}
