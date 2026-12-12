use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppConfig {
    pub application_name: String,
    pub default_limit: u32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            application_name: String::from("yt-cleaner"),
            default_limit: 50,
        }
    }
}

impl AppConfig {
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            !self.application_name.trim().is_empty(),
            "Application name must not be empty",
        );

        anyhow::ensure!(
            self.default_limit > 0,
            "Default limit must be greater than zero"
        );

        Ok(())
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;

        let content =
            serde_json::to_string_pretty(self).context("Failed to serialize configuration")?;

        fs::write(path, content)
            .with_context(|| format!("Failed to write configuration file: {}", path.display()))?;

        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read configuration file: {}", path.display()))?;

        let config: Self =
            serde_json::from_str(&content).context("Failed to deserialize configuration")?;

        config.validate()?;

        Ok(config)
    }

    pub fn resolve_limit(&self, limit: Option<u32>) -> u32 {
        limit.unwrap_or(self.default_limit)
    }
}

#[derive(Debug)]
pub struct ConfigPaths {
    pub config_dir: PathBuf,
    pub config_file: PathBuf,
    pub client_secret_file: PathBuf,
    pub token_file: PathBuf,
}

impl ConfigPaths {
    pub fn new(config_dir: PathBuf) -> Self {
        Self {
            config_file: config_dir.join("config.json"),
            client_secret_file: config_dir.join("client_secret.json"),
            token_file: config_dir.join("token.json"),
            config_dir,
        }
    }

    pub fn resolve() -> Result<Self> {
        if let Some(value) = env::var_os("YT_CLEANER_CONFIG_DIR") {
            anyhow::ensure!(!value.is_empty(), "YT_CLEANER_CONFIG_DIR must not be empty");

            return Ok(Self::new(PathBuf::from(value)));
        }

        let home_dir = dirs::home_dir().context("Failed to locate home directory")?;

        let config_dir = home_dir.join(".config").join("yt-cleaner");

        Ok(Self::new(config_dir))
    }

    pub fn ensure_directory(&self) -> Result<()> {
        fs::create_dir_all(&self.config_dir).with_context(|| {
            format!(
                "Failed to create configuration directory: {}",
                self.config_dir.display()
            )
        })?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Ok;
    use tempfile::tempdir;

    #[test]
    fn should_create_default_config() {
        let config = AppConfig::default();

        assert_eq!(config.application_name, "yt-cleaner");
        assert_eq!(config.default_limit, 50);
    }

    #[test]
    fn should_build_config_paths() -> Result<()> {
        let directory = tempdir()?;

        let paths = ConfigPaths::new(directory.path().to_path_buf());

        assert_eq!(paths.config_file, directory.path().join("config.json"));

        assert_eq!(paths.token_file, directory.path().join("token.json"));

        Ok(())
    }

    #[test]
    fn should_create_config_directory() -> Result<()> {
        let directory = tempdir()?;

        let config_dir = directory.path().join("nested").join("yt-cleaner");

        let paths = ConfigPaths::new(config_dir);

        paths.ensure_directory()?;

        assert!(paths.config_dir.is_dir());

        Ok(())
    }

    #[test]
    fn should_save_config() -> Result<()> {
        let directory = tempdir()?;

        let path = directory.path().join("config.json");

        let config = AppConfig::default();

        config.save(&path)?;

        assert!(path.is_file());

        let content = fs::read_to_string(&path)?;

        let saved: AppConfig = serde_json::from_str(&content)?;

        assert_eq!(saved, config);

        Ok(())
    }

    #[test]
    fn should_load_config() -> Result<()> {
        let directory = tempdir()?;

        let path = directory.path().join("config.json");

        let content = r#"{
                "application_name": "custom-cleaner",
                "default_limit": 100
            }"#;

        fs::write(&path, content)?;

        let config = AppConfig::load(&path)?;

        assert_eq!(config.application_name, "custom-cleaner");

        assert_eq!(config.default_limit, 100);

        Ok(())
    }

    #[test]
    fn should_save_and_load_config() -> Result<()> {
        let directory = tempdir()?;

        let path = directory.path().join("config.json");

        let original = AppConfig {
            application_name: String::from("custom-cleaner"),
            default_limit: 150,
        };

        original.save(&path)?;

        let loaded = AppConfig::load(&path)?;

        assert_eq!(original, loaded);

        Ok(())
    }

    #[test]
    fn should_reject_missing_config() -> Result<()> {
        let directory = tempdir()?;

        let path = directory.path().join("missing.json");

        let result = AppConfig::load(&path);

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_reject_invalid_json() -> Result<()> {
        let directory = tempdir()?;

        let path = directory.path().join("config.json");

        fs::write(&path, "invalid-json")?;

        let result = AppConfig::load(&path);

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_reject_zero_default_limit() {
        let config = AppConfig {
            application_name: String::from("yt-cleaner"),
            default_limit: 0,
        };

        let result = config.validate();

        assert!(result.is_err());
    }

    #[test]
    fn should_reject_empty_application_name() {
        let config = AppConfig {
            application_name: String::new(),
            default_limit: 50,
        };

        let result = config.validate();

        assert!(result.is_err());
    }

    #[test]
    fn should_reject_invalid_config_on_load() -> Result<()> {
        let directory = tempdir()?;

        let path = directory.path().join("config.json");

        let content = r#"{
            "application_name": "yt-cleaner",
            "default_limit": 0
        }"#;

        fs::write(&path, content)?;

        let result = AppConfig::load(&path);

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_use_default_config_limt() {
        let config = AppConfig::default();

        let limit = config.resolve_limit(None);

        assert_eq!(limit, 50);
    }

    #[test]
    fn should_use_custom_config_limit() {
        // Arrange
        let config = AppConfig {
            default_limit: 100,
            ..AppConfig::default()
        };

        // Act
        let limit = config.resolve_limit(None);

        // Assert
        assert_eq!(limit, 100);
    }

    #[test]
    fn should_override_config_limit_with_cli_limit() {
        // Arrange
        let config = AppConfig {
            default_limit: 100,
            ..AppConfig::default()
        };

        // Act
        let limit = config.resolve_limit(Some(200));

        // Assert
        assert_eq!(limit, 200);
    }

    #[test]
    fn should_allow_cli_limit_lower_than_config_limit() {
        // Arrange
        let config = AppConfig {
            default_limit: 100,
            ..AppConfig::default()
        };

        // Act
        let limit = config.resolve_limit(Some(10));

        // Assert
        assert_eq!(limit, 10);
    }
}
