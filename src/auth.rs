use std::{fs, path::Path};

use anyhow::{Context, Ok, Result};
use serde::Deserialize;

// pub const YOUTUBE_SCOPE: &str = "https://www.googleapis.com/auth/youtube.force-ssl";

#[derive(Deserialize)]
pub struct GoogleCredentials {
    pub installed: GoogleOAuthClient,
}

#[derive(Deserialize)]
pub struct GoogleOAuthClient {
    pub client_id: String,
    pub client_secret: String,
    pub project_id: String,
    pub auth_uri: String,
    pub token_uri: String,
    pub redirect_uris: Vec<String>,
}

impl GoogleOAuthClient {
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            !self.client_id.trim().is_empty(),
            "OAuth client ID must not be empty"
        );

        anyhow::ensure!(
            !self.client_secret.trim().is_empty(),
            "OAuth client secret must not be empty"
        );

        anyhow::ensure!(
            !self.project_id.trim().is_empty(),
            "Google project ID must not be empty"
        );

        anyhow::ensure!(
            self.auth_uri == "https://accounts.google.com/o/oauth2/auth"
                || self.auth_uri == "https://accounts.google.com/o/oauth2/v2/auth",
            "Invalid Google authorization endpoint",
        );

        anyhow::ensure!(
            self.token_uri == "https://oauth2.googleapis.com/token",
            "Invalid Google token endpoint"
        );

        anyhow::ensure!(
            !self.redirect_uris.is_empty(),
            "OAuth redirect URIs must not be empty"
        );

        Ok(())
    }
}

impl GoogleCredentials {
    pub fn load(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read Google credentials: {}", path.display()))?;

        let credentials: Self =
            serde_json::from_str(&content).context("Failed to deserialize Google credentials")?;

        credentials.installed.validate()?;

        Ok(credentials)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn valid_credentials_json() -> &'static str {
        r#"{
            "installed": {
                "client_id": "test-client-id",
                "client_secret": "test-client-secret",
                "project_id": "test-project",
                "auth_uri": "https://accounts.google.com/o/oauth2/auth",
                "token_uri": "https://oauth2.googleapis.com/token",
                "redirect_uris": [
                    "http://localhost"
                ]
            }
        }"#
    }

    #[test]
    fn should_deserialize_google_credentials() -> Result<()> {
        let content = valid_credentials_json();

        let credentials: GoogleCredentials = serde_json::from_str(content)?;

        assert_eq!(credentials.installed.client_id, "test-client-id",);

        assert_eq!(credentials.installed.project_id, "test-project",);

        Ok(())
    }

    #[test]
    fn should_validate_google_credentials() -> Result<()> {
        let credentials: GoogleCredentials = serde_json::from_str(valid_credentials_json())?;

        let result = credentials.installed.validate();

        assert!(result.is_ok());

        Ok(())
    }

    #[test]
    fn should_reject_empty_client_id() -> Result<()> {
        let mut credentials: GoogleCredentials = serde_json::from_str(valid_credentials_json())?;

        credentials.installed.client_id = String::new();

        let result = credentials.installed.validate();

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_reject_invalid_token_endpoint() -> Result<()> {
        let mut credentials: GoogleCredentials = serde_json::from_str(valid_credentials_json())?;

        credentials.installed.token_uri = String::from("https://example.com/token");

        let result = credentials.installed.validate();

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_load_google_credentials() -> Result<()> {
        let directory = tempdir()?;

        let path = directory.path().join("client_secret.json");

        fs::write(&path, valid_credentials_json())?;

        let credentials = GoogleCredentials::load(&path)?;

        assert_eq!(credentials.installed.project_id, "test-project");

        Ok(())
    }

    #[test]
    fn should_reject_missing_credentials() -> Result<()> {
        let directory = tempdir()?;

        let path = directory.path().join("missing.json");

        let result = GoogleCredentials::load(&path);

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_reject_empty_client_secret() -> Result<()> {
        let mut credentials: GoogleCredentials = serde_json::from_str(valid_credentials_json())?;

        credentials.installed.client_secret = String::new();

        let result = credentials.installed.validate();

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_reject_empty_project_id() -> Result<()> {
        let mut credentials: GoogleCredentials = serde_json::from_str(valid_credentials_json())?;

        credentials.installed.project_id = String::new();

        let result = credentials.installed.validate();

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_reject_invalid_auth_endpoint() -> Result<()> {
        let mut credentials: GoogleCredentials = serde_json::from_str(valid_credentials_json())?;

        credentials.installed.auth_uri = String::from("https://example.com/o/oauth2/auth");

        let result = credentials.installed.validate();

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_reject_empty_redirect_uris() -> Result<()> {
        let mut credentials: GoogleCredentials = serde_json::from_str(valid_credentials_json())?;

        credentials.installed.redirect_uris.clear();

        let result = credentials.installed.validate();

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_reject_invalid_credentials_json() -> Result<()> {
        let directory = tempdir()?;

        let path = directory.path().join("client_secret.json");

        let content = String::from("invalid-json");

        fs::write(&path, content)?;

        let result = GoogleCredentials::load(&path);

        assert!(result.is_err());

        Ok(())
    }

    #[test]
    fn should_reject_web_application_credentials() -> Result<()> {
        let directory = tempdir()?;

        let path = directory.path().join("client_secret.json");

        let content = r#"{
            "web": {
                "client_id": "test-client-id",
                "client_secret": "test-client-secret"
            }
        }"#;

        fs::write(&path, content)?;

        let result = GoogleCredentials::load(&path);

        assert!(result.is_err());

        Ok(())
    }
}
