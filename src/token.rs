use std::{
    fs::{self},
    io::{ErrorKind, Write},
    path::Path,
    time::Duration,
};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

#[derive(Deserialize, Serialize)]
pub struct StoredToken {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<u64>,
}

impl StoredToken {
    pub fn new(
        access_token: String,
        refresh_token: Option<String>,
        received_at: u64,
        expires_in: Option<Duration>,
    ) -> Result<Self> {
        // Validate access token and refresh token.
        Self::validate_fields(&access_token, refresh_token.as_deref())?;

        let expires_at = match expires_in {
            Some(duration) => {
                let received_at = Duration::from_secs(received_at);
                let calculated = received_at.checked_add(duration);

                let timestamp = calculated.context("Token expiration timestamp overflow")?;
                Some(timestamp.as_secs())
            }
            None => None,
        };

        // Construct and return StoredToken.
        Ok(StoredToken {
            access_token,
            refresh_token,
            expires_at,
        })
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        // Validate access token and refresh token.
        Self::validate_fields(&self.access_token, self.refresh_token.as_deref())?;

        // Resolve parent directory.
        let parent = path.parent().context("Invalid token file path")?;

        let parent_path = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };

        // Create parent directory.
        fs::create_dir_all(parent_path).context("Failed to create token directory")?;

        // Serialize token to JSON.
        let json = serde_json::to_string_pretty(self).context("Failed to serialize token")?;

        // Create temporary file.
        let mut temp_file =
            NamedTempFile::new_in(parent_path).context("Failed to create temporary token file")?;

        // Set Unix file permissions.

        #[cfg(unix)]
        {
            let permissions = fs::Permissions::from_mode(0o600);

            temp_file
                .as_file()
                .set_permissions(permissions)
                .context("Failed to set token file permissions")?;
        }

        // Write and sync token data.
        temp_file
            .write_all(json.as_bytes())
            .context("Failed to write token file")?;

        temp_file
            .as_file()
            .sync_all()
            .context("Failed to sync token file")?;

        // Persist temporary file.
        temp_file
            .persist(path)
            .context("Failed to replace token file")?;

        Ok(())
    }

    pub fn load(path: &Path) -> Result<Option<Self>> {
        let content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(error) => {
                if error.kind() == ErrorKind::NotFound {
                    return Ok(None);
                }
                anyhow::bail!("Failed to read token file");
            }
        };

        let token: Self = serde_json::from_str(&content)
            .map_err(|_| anyhow::anyhow!("Failed to deserialize token"))?;

        Self::validate_fields(&token.access_token, token.refresh_token.as_deref())?;

        Ok(Some(token))
    }

    pub fn delete(path: &Path) -> Result<()> {
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) => {
                if error.kind() == ErrorKind::NotFound {
                    return Ok(());
                }
                anyhow::bail!("Failed to delete token file");
            }
        }
    }

    pub fn is_expired(&self, now: u64) -> Option<bool> {
        let expires_at = self.expires_at?;
        Some(now >= expires_at)
    }

    fn validate_fields(access_token: &str, refresh_token: Option<&str>) -> Result<()> {
        // Validate access token.
        anyhow::ensure!(
            !access_token.trim().is_empty(),
            "Access token must not be empty"
        );

        // Validate optional refresh token.
        if let Some(rt) = refresh_token {
            anyhow::ensure!(!rt.trim().is_empty(), "Refresh token must not be empty");
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_create_valid_stored_token() {
        let access_token = "test-access-token".to_owned();
        let refresh_token = Some("test-refresh-token".to_owned());
        let received_at = 1_800_000_000;
        let expires_in = Some(Duration::from_secs(3600));

        let result = StoredToken::new(access_token, refresh_token, received_at, expires_in);
        let token = result.expect("Expected a valid stored token");

        assert_eq!(token.access_token, "test-access-token");
        assert_eq!(token.refresh_token, Some("test-refresh-token".to_owned()));
        assert_eq!(token.expires_at, Some(1800003600));
    }

    #[test]
    fn should_allow_missing_refresh_token() {
        let access_token = "test-access-token".to_owned();
        let refresh_token = None;
        let received_at = 1_800_000_000;
        let expires_in = Some(Duration::from_secs(3600));

        let result = StoredToken::new(access_token, refresh_token, received_at, expires_in);
        let token = result.expect("Expected a valid stored token");

        assert_eq!(token.access_token, "test-access-token");
        assert_eq!(token.refresh_token, None);
        assert_eq!(token.expires_at, Some(1800003600));
    }

    #[test]
    fn should_allow_unknown_expiration() {
        let access_token = "test-access-token".to_owned();
        let refresh_token = Some("test-refresh-token".to_owned());
        let received_at = 1_800_000_000;
        let expires_in = None;

        let result = StoredToken::new(access_token, refresh_token, received_at, expires_in);
        let token = result.expect("Expected a valid stored token");

        assert_eq!(token.access_token, "test-access-token");
        assert_eq!(token.refresh_token, Some("test-refresh-token".to_owned()));
        assert_eq!(token.expires_at, None);
    }

    #[test]
    fn should_reject_empty_access_token() {
        let access_token = String::new();
        let refresh_token = Some("test-refresh-token".to_owned());
        let received_at = 1_800_000_000;
        let expires_in = Some(Duration::from_secs(3600));

        let error = StoredToken::new(access_token, refresh_token, received_at, expires_in)
            .err()
            .expect("Expected a validation error");

        assert_eq!(error.to_string(), "Access token must not be empty");
    }

    #[test]
    fn should_reject_blank_access_token() {
        let access_token = "  ".to_owned();
        let refresh_token = Some("test-refresh-token".to_owned());
        let received_at = 1_800_000_000;
        let expires_in = Some(Duration::from_secs(3600));

        let error = StoredToken::new(access_token, refresh_token, received_at, expires_in)
            .err()
            .expect("Expected a validation error");

        assert_eq!(error.to_string(), "Access token must not be empty");
    }

    #[test]
    fn should_reject_empty_refresh_token() {
        let access_token = "test-access-token".to_owned();
        let refresh_token = Some("".to_owned());
        let received_at = 1_800_000_000;
        let expires_in = Some(Duration::from_secs(3600));

        let error = StoredToken::new(access_token, refresh_token, received_at, expires_in)
            .err()
            .expect("Expected a validation error");

        assert_eq!(error.to_string(), "Refresh token must not be empty");
    }

    #[test]
    fn should_reject_blank_refresh_token() {
        let access_token = "test-access-token".to_owned();
        let refresh_token = Some("  ".to_owned());
        let received_at = 1_800_000_000;
        let expires_in = Some(Duration::from_secs(3600));

        let error = StoredToken::new(access_token, refresh_token, received_at, expires_in)
            .err()
            .expect("Expected a validation error");

        assert_eq!(error.to_string(), "Refresh token must not be empty");
    }

    #[test]
    fn should_accept_zero_lifetime() {
        let access_token = "test-access-token".to_owned();
        let refresh_token = Some("test-refresh-token".to_owned());
        let received_at = 1_800_000_000;
        let expires_in = Some(Duration::from_secs(0));

        let result = StoredToken::new(access_token, refresh_token, received_at, expires_in);
        let token = result.expect("Expected a valid stored token");

        assert_eq!(token.expires_at, Some(1_800_000_000));
    }

    #[test]
    fn should_reject_expiration_timestamp_overflow() {
        let access_token = "test-access-token".to_owned();
        let refresh_token = Some("test-refresh-token".to_owned());
        let received_at = u64::MAX;
        let expires_in = Some(Duration::from_secs(1));

        let error = StoredToken::new(access_token, refresh_token, received_at, expires_in)
            .err()
            .expect("Expected a validation error");

        assert_eq!(error.to_string(), "Token expiration timestamp overflow");
    }

    #[test]
    fn should_serialize_and_deserialize_stored_token() {
        let access_token = "test-access-token".to_owned();
        let refresh_token = Some("test-refresh-token".to_owned());
        let received_at = 1_800_000_000;
        let expires_in = Some(Duration::from_secs(3600));

        let original = StoredToken::new(access_token, refresh_token, received_at, expires_in)
            .expect("Expected a valid stored token");

        let json = serde_json::to_string(&original).expect("Failed to serialize stored token");
        let restored: StoredToken =
            serde_json::from_str(&json).expect("Failed to deserialize stored token");

        assert_eq!(original.access_token, restored.access_token);
        assert_eq!(original.refresh_token, restored.refresh_token);
        assert_eq!(original.expires_at, restored.expires_at);
    }

    #[test]
    fn should_save_token_to_file() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let token = StoredToken::new(
            "test-access-token".to_owned(),
            Some("test-refresh-token".to_owned()),
            1_800_000_000,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");

        token.save(&path).expect("Failed to save token");

        assert!(path.is_file());

        let content = fs::read_to_string(&path).expect("Failed to read token file");

        let restored: StoredToken =
            serde_json::from_str(&content).expect("Failed to deserialize token");

        assert_eq!(token.access_token, restored.access_token);
        assert_eq!(token.refresh_token, restored.refresh_token);
        assert_eq!(token.expires_at, restored.expires_at);
    }

    #[test]
    fn should_create_missing_token_directory() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let parent = dir.path().join("nested/config");
        let path = parent.join("token.json");

        assert!(!parent.exists());

        let token = StoredToken::new(
            "test-access-token".to_owned(),
            Some("test-refresh-token".to_owned()),
            1_800_000_000,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");

        token.save(&path).expect("Failed to save token");

        assert!(parent.is_dir());
        assert!(path.is_file());
    }

    #[test]
    fn should_replace_existing_token_file() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let token = StoredToken::new(
            "old-access-token".to_owned(),
            Some("old-refresh-token".to_owned()),
            1_800_000_000,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");

        token.save(&path).expect("Failed to save token");

        assert!(path.is_file());

        let token = StoredToken::new(
            "new-access-token".to_owned(),
            Some("new-refresh-token".to_owned()),
            1_800_007_200,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");

        token.save(&path).expect("Failed to save token");

        let content = fs::read_to_string(&path).expect("Failed to read token file");

        let restored: StoredToken =
            serde_json::from_str(&content).expect("Failed to deserialize token");

        assert_eq!(token.access_token, restored.access_token);
        assert_eq!(token.refresh_token, restored.refresh_token);
        assert_eq!(token.expires_at, restored.expires_at);
    }

    #[cfg(unix)]
    #[test]
    fn should_set_secure_token_file_permissions() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let token = StoredToken::new(
            "old-access-token".to_owned(),
            Some("old-refresh-token".to_owned()),
            1_800_000_000,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");

        token.save(&path).expect("Failed to save token");

        let metadata = fs::metadata(&path).expect("Failed to read metadata");
        let mode = metadata.permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn should_reject_invalid_token_file_path() {
        let path = Path::new("/");

        let token = StoredToken::new(
            "old-access-token".to_owned(),
            Some("old-refresh-token".to_owned()),
            1_800_000_000,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");

        let error = token.save(path).expect_err("Expected a storage error");

        assert_eq!(error.to_string(), "Invalid token file path");
    }

    #[test]
    fn should_reject_invalid_token_before_saving() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let token = StoredToken {
            access_token: String::new(),
            refresh_token: None,
            expires_at: None,
        };

        let error = token.save(&path).expect_err("Expected a storage error");

        assert_eq!(error.to_string(), "Access token must not be empty");
        assert!(!path.exists());
    }

    #[test]
    fn should_return_error_when_token_directory_creation_fails() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let blocked = dir.path().join("blocked");
        fs::write(&blocked, "dummy").expect("Failed to create blocking file");
        let path = blocked.join("token.json");

        let token = StoredToken::new(
            "old-access-token".to_owned(),
            Some("old-refresh-token".to_owned()),
            1_800_000_000,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");

        let error = token.save(&path).expect_err("Expected a storage error");
        assert_eq!(error.to_string(), "Failed to create token directory");
    }

    #[test]
    fn should_load_stored_token() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let token = StoredToken::new(
            "test-access-token".to_owned(),
            Some("test-refresh-token".to_owned()),
            1_800_000_000,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");

        token.save(&path).expect("Failed to save token");

        let restored = StoredToken::load(&path)
            .expect("Failed to load token")
            .expect("Expected stored token");

        assert_eq!(token.access_token, restored.access_token);
        assert_eq!(token.refresh_token, restored.refresh_token);
        assert_eq!(token.expires_at, restored.expires_at);
    }

    #[test]
    fn should_return_none_when_token_file_is_missing() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let result = StoredToken::load(&path).expect("Failed to load token");

        assert!(result.is_none());
    }

    #[test]
    fn should_reject_invalid_token_json() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        fs::write(&path, "not-valid-json").expect("Failed to create invalid JSON");

        let error = StoredToken::load(&path)
            .err()
            .expect("Expected a storage error");

        assert_eq!(error.to_string(), "Failed to deserialize token");
    }

    #[test]
    fn should_reject_empty_access_token_on_load() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let content = r#"{
            "access_token": "",
            "refresh_token": null,
            "expires_at": 1800003600
        }"#;

        fs::write(&path, content).expect("Failed to create invalid JSON");

        let error = StoredToken::load(&path)
            .err()
            .expect("Expected a token empty error");

        assert_eq!(error.to_string(), "Access token must not be empty");
    }

    #[test]
    fn should_reject_blank_refresh_token_on_load() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let content = r#"{
            "access_token": "test-access-token",
            "refresh_token": "   ",
            "expires_at": 1800003600
        }"#;

        fs::write(&path, content).expect("Failed to create invalid JSON");

        let error = StoredToken::load(&path)
            .err()
            .expect("Expected a token empty error");

        assert_eq!(error.to_string(), "Refresh token must not be empty");
    }

    #[test]
    fn should_load_token_without_refresh_token() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let token = StoredToken::new(
            "test-access-token".to_owned(),
            None,
            1_800_000_000,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");

        token.save(&path).expect("Failed to save token");

        let restored = StoredToken::load(&path)
            .expect("Failed to load token")
            .expect("Expected stored token");

        assert_eq!(restored.access_token, token.access_token);
        assert_eq!(restored.refresh_token, None);
        assert_eq!(restored.expires_at, Some(1_800_003_600));
    }

    #[test]
    fn should_load_token_with_unknown_expiration() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let token = StoredToken::new(
            "test-access-token".to_owned(),
            Some("test-refresh-token".to_owned()),
            1_800_000_000,
            None,
        )
        .expect("Expected a valid stored token");

        token.save(&path).expect("Failed to save token");

        let restored = StoredToken::load(&path)
            .expect("Failed to load token")
            .expect("Expected stored token");

        assert_eq!(restored.access_token, token.access_token);
        assert_eq!(restored.refresh_token, token.refresh_token);
        assert_eq!(restored.expires_at, None);
    }

    #[test]
    fn should_return_error_when_token_file_cannot_be_read() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path();

        let error = StoredToken::load(path)
            .err()
            .expect("Expected a storage error");

        assert_eq!(error.to_string(), "Failed to read token file");
    }

    #[test]
    fn should_delete_existing_token_file() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let config_path = dir.path().join("config.json");

        fs::write(&config_path, "{}").expect("Failed to create config file");

        let path = dir.path().join("token.json");

        let token = StoredToken::new(
            "test-access-token".to_owned(),
            Some("test-refresh-token".to_owned()),
            1_800_000_000,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");
        token.save(&path).expect("Failed to save token");

        assert!(path.is_file());

        StoredToken::delete(&path).expect("Failed to delete token");

        assert!(!path.exists());
        assert!(config_path.is_file());
        assert!(dir.path().is_dir());
    }

    #[test]
    fn should_succeed_when_token_file_is_missing() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        StoredToken::delete(&path).expect("Expected successful deletion");

        assert!(!path.exists());
    }

    #[test]
    fn should_allow_repeated_token_deletion() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        let token = StoredToken::new(
            "test-access-token".to_owned(),
            Some("test-refresh-token".to_owned()),
            1_800_000_000,
            Some(Duration::from_secs(3600)),
        )
        .expect("Expected a valid stored token");
        token.save(&path).expect("Failed to save token");

        StoredToken::delete(&path).expect("Expected successful deletion");
        assert!(!path.exists());

        StoredToken::delete(&path).expect("Expected successful deletion");
        assert!(!path.exists());
    }

    #[test]
    fn should_delete_invalid_token_file() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");
        let path = dir.path().join("token.json");

        fs::write(&path, "not-valid-json").expect("Failed to create invalid JSON");

        StoredToken::delete(&path).expect("Expected successful deletion");
        assert!(!path.exists());
    }

    #[test]
    fn should_return_error_when_token_file_cannot_be_deleted() {
        let dir = tempfile::tempdir().expect("Failed to create temporary directory");

        let path = dir.path();

        let error = StoredToken::delete(path).expect_err("Expected a deletion error");

        assert_eq!(error.to_string(), "Failed to delete token file");

        assert!(path.is_dir());
    }

    #[test]
    fn is_expired_returns_false_before_expiration() {
        let token = StoredToken {
            access_token: "test-access-token".to_owned(),
            refresh_token: None,
            expires_at: Some(3600),
        };

        let actual = token.is_expired(0).expect("Expected token is not expired");

        assert!(!actual);
    }

    #[test]
    fn is_expired_returns_false_one_second_before_expiration() {
        let token = StoredToken {
            access_token: "test-access-token".to_owned(),
            refresh_token: None,
            expires_at: Some(3600),
        };

        let actual = token
            .is_expired(3599)
            .expect("Expected token is not expired");

        assert!(!actual);
    }

    #[test]
    fn is_expired_returns_true_at_expiration() {
        let token = StoredToken {
            access_token: "test-access-token".to_owned(),
            refresh_token: None,
            expires_at: Some(3600),
        };

        let actual = token.is_expired(3600).expect("Expected token is expired");

        assert!(actual);
    }

    #[test]
    fn is_expired_returns_true_after_expiration() {
        let token = StoredToken {
            access_token: "test-access-token".to_owned(),
            refresh_token: None,
            expires_at: Some(3600),
        };

        let actual = token.is_expired(3601).expect("Expected token is expired");

        assert!(actual);
    }

    #[test]
    fn is_expired_returns_none_when_expiration_is_unknown() {
        let token = StoredToken {
            access_token: "test-access-token".to_owned(),
            refresh_token: None,
            expires_at: None,
        };

        let result = token.is_expired(3600);

        assert_eq!(result, None);
    }

    #[test]
    fn is_expired_returns_true_for_zero_expiration() {
        let token = StoredToken {
            access_token: "test-access-token".to_owned(),
            refresh_token: None,
            expires_at: Some(0),
        };

        let actual = token.is_expired(0).expect("Expected token is expired");

        assert!(actual);
    }

    #[test]
    fn is_expired_handles_maximum_timestamp() {
        let token = StoredToken {
            access_token: "test-access-token".to_owned(),
            refresh_token: None,
            expires_at: Some(u64::MAX),
        };

        let actual = token
            .is_expired(u64::MAX)
            .expect("Expected token is expired");

        assert!(actual);
    }
}
