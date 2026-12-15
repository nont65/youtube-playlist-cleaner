use anyhow::{Context, Result};
use oauth2::{
    AuthType, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointNotSet,
    EndpointSet, PkceCodeChallenge, RedirectUrl, RefreshToken, Scope, TokenResponse, TokenUrl,
    basic::{BasicClient, BasicTokenResponse},
    reqwest::{self},
};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::net::TcpListener;

use crate::callback::receive_authorization_code;
use crate::{auth::GoogleCredentials, token::StoredToken};

const YOUTUBE_SCOPE: &str = "https://www.googleapis.com/auth/youtube.force-ssl";

const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";

const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

type ConfiguredClient =
    BasicClient<EndpointSet, EndpointNotSet, EndpointNotSet, EndpointNotSet, EndpointSet>;

#[derive(Debug, PartialEq, Eq)]
enum RefreshDecision {
    Reuse,
    Refresh,
    Reauthorize,
    ReuseUnknown,
}

pub async fn login(
    credentials: GoogleCredentials,
    timeout_secs: u64,
    no_browser: bool,
) -> Result<StoredToken> {
    // Create a local callback listener.
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .context("Failed to bind OAuth callback server")?;

    let port = listener.local_addr()?.port();

    let redirect_uri = format!("http://127.0.0.1:{port}/");

    // Configure the OAuth client.
    let client = BasicClient::new(ClientId::new(credentials.installed.client_id))
        .set_auth_type(AuthType::RequestBody)
        .set_client_secret(ClientSecret::new(credentials.installed.client_secret))
        .set_auth_uri(AuthUrl::new(GOOGLE_AUTH_URL.to_owned())?)
        .set_token_uri(TokenUrl::new(GOOGLE_TOKEN_URL.to_owned())?)
        .set_redirect_uri(RedirectUrl::new(redirect_uri)?);

    // Generate PKCE credentials.
    let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();

    let (auth_url, csrf_token) = client
        .authorize_url(CsrfToken::new_random)
        .add_scope(Scope::new(YOUTUBE_SCOPE.to_owned()))
        .set_pkce_challenge(pkce_challenge)
        .add_extra_param("access_type", "offline")
        .add_extra_param("prompt", "consent")
        .url();

    // Open the user's default browser.
    let should_print_url = if no_browser {
        println!("Manual browser mode enabled.");

        true
    } else {
        println!("Opening Google authorization page...");

        if open::that(auth_url.as_str()).is_err() {
            eprintln!("Warning: Failed to open browser.");

            true
        } else {
            false
        }
    };

    if should_print_url {
        println!("Open the following URL in your browser:");

        println!("\n{}\n", auth_url.as_str());
    }

    let login_timeout = Duration::from_secs(timeout_secs);

    // Wait for the OAuth callback.
    println!(
        "Waiting for Google authorization (timeout: {} seconds)...",
        timeout_secs,
    );

    let code = tokio::time::timeout(
        login_timeout,
        receive_authorization_code(listener, csrf_token.secret().to_owned()),
    )
    .await
    .context("Google authorization timed out")??;

    println!("Authorization code received.");

    // Create a secure HTTP client.
    let http_client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .build()
        .context("Failed to create OAuth HTTP client")?;

    // Exchange the authorization code for tokens.
    let mut token = client
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(pkce_verifier)
        .request_async(&http_client)
        .await
        .map_err(|_| anyhow::anyhow!("Google token exchange failed"))?;

    let mut received_token_time = Instant::now();
    let mut received_at = current_unix_timestamp()?;

    anyhow::ensure!(
        !token.access_token().secret().is_empty(),
        "Google returned an empty access token"
    );

    println!("Google authorization successful.");
    println!("Access token received.");
    println!("Token type: {:#?}", token.token_type());
    match token.expires_in() {
        Some(duration) => println!("Expires in: {} seconds", duration.as_secs()),
        None => println!("Expires in: Unknown"),
    }
    match token.refresh_token() {
        Some(_) => println!("Refresh token: Available"),
        None => println!("Refresh token: Not available"),
    };

    // Simulate Token Expired
    // let simulated_elapsed = Duration::from_secs(7200);
    // let is_token_expired = is_access_token_expired(token.expires_in(), simulated_elapsed);
    let is_token_expired =
        is_access_token_expired(token.expires_in(), received_token_time.elapsed());
    let token_expired_status = match is_token_expired {
        Some(true) => "Expired",
        Some(false) => "Valid",
        None => "Unknown",
    };
    println!("Access token status: {}", token_expired_status);

    match determine_refresh_decision(is_token_expired, token.refresh_token().is_some()) {
        RefreshDecision::Reuse => {
            println!("Access token is still valid. Refresh not required.");
        }

        RefreshDecision::Refresh => {
            println!("Refreshing access token...");

            // Obtain the refresh token.
            let refresh_token = token.refresh_token().context(
                "Access token expired and no refresh token is available. Please login again.",
            )?;

            // Reuse refresh implementation from Part B.
            let refreshed_token =
                refresh_access_token(&client, &http_client, refresh_token).await?;
            // Capture the new receipt time.
            let new_receive_token_time = Instant::now();
            let new_received_at = current_unix_timestamp()?;

            // Merge the original and refreshed responses.
            let new_token = merge_token_response(&token, refreshed_token);

            // Replace the active token response.
            token = new_token;

            // Update the active receipt time.
            received_token_time = new_receive_token_time;
            received_at = new_received_at;

            println!("Access token refresh successful.");
            println!("New access token received.");

            //Display updated metadata.
            match token.expires_in() {
                Some(duration) => {
                    println!("Updated expires in: {} seconds", duration.as_secs())
                }
                None => println!("Updated expires in: Unknown"),
            }
            match token.refresh_token() {
                Some(_) => println!("Updated refresh token: Available"),
                None => println!("Updated refresh token: Not available"),
            };
            let token_expired_status =
                match is_access_token_expired(token.expires_in(), received_token_time.elapsed()) {
                    Some(true) => "Expired",
                    Some(false) => "Valid",
                    None => "Unknown",
                };
            println!("Updated access token status: {}", token_expired_status);
        }

        RefreshDecision::Reauthorize => {
            anyhow::bail!(
                "Access token expired and no refresh token is available. Please login again."
            );
        }

        RefreshDecision::ReuseUnknown => {
            println!("Access token expiration is unknown. Refresh skipped.");
        }
    }

    let access_token = token.access_token().secret().to_string();
    let refresh_token = token
        .refresh_token()
        .map(|refresh_token| refresh_token.secret().to_string());
    let expires_in = token.expires_in();

    let stored_token = StoredToken::new(access_token, refresh_token, received_at, expires_in)?;

    Ok(stored_token)
}

fn is_access_token_expired(expires_in: Option<Duration>, elapsed: Duration) -> Option<bool> {
    expires_in.map(|duration| elapsed >= duration)
}

async fn refresh_access_token(
    client: &ConfiguredClient,
    http_client: &reqwest::Client,
    refresh_token: &RefreshToken,
) -> Result<BasicTokenResponse> {
    // Exchange the refresh token.
    let token = client
        .exchange_refresh_token(refresh_token)
        .request_async(http_client)
        .await
        .map_err(|_| anyhow::anyhow!("Google token refresh failed"))?;

    anyhow::ensure!(
        !token.access_token().secret().is_empty(),
        "Google returned an empty access token"
    );

    Ok(token)
}

fn determine_refresh_decision(expired: Option<bool>, has_refresh_token: bool) -> RefreshDecision {
    match (expired, has_refresh_token) {
        (Some(false), _) => RefreshDecision::Reuse,
        (Some(true), true) => RefreshDecision::Refresh,
        (Some(true), false) => RefreshDecision::Reauthorize,
        (None, _) => RefreshDecision::ReuseUnknown,
    }
}

fn merge_token_response(
    original: &BasicTokenResponse,
    mut refreshed: BasicTokenResponse,
) -> BasicTokenResponse {
    if refreshed.refresh_token().is_none() {
        refreshed.set_refresh_token(original.refresh_token().cloned());
    }
    refreshed
}

pub fn current_unix_timestamp() -> Result<u64> {
    // Get the current system time.
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("System time is before Unix epoch")?;

    Ok(duration.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use oauth2::{AccessToken, EmptyExtraTokenFields, basic::BasicTokenType};

    fn create_test_token(
        access_token: &str,
        refresh_token: Option<&str>,
        expires_in: Option<Duration>,
    ) -> BasicTokenResponse {
        let mut token = BasicTokenResponse::new(
            AccessToken::new(access_token.to_owned()),
            BasicTokenType::Bearer,
            EmptyExtraTokenFields {},
        );
        token.set_refresh_token(refresh_token.map(|t| RefreshToken::new(t.to_owned())));
        token.set_expires_in(expires_in.as_ref());

        token
    }

    #[test]
    fn should_not_expire_new_access_token() {
        let expires_in = Some(Duration::from_secs(3600));
        let elapsed = Duration::ZERO;

        let result = is_access_token_expired(expires_in, elapsed);

        assert_eq!(result, Some(false));
    }

    #[test]
    fn should_not_expire_token_before_lifetime() {
        let expires_in = Some(Duration::from_secs(3600));
        let elapsed = Duration::from_secs(3599);

        let result = is_access_token_expired(expires_in, elapsed);

        assert_eq!(result, Some(false));
    }

    #[test]
    fn should_expire_token_at_lifetime() {
        let expires_in = Some(Duration::from_secs(3600));
        let elapsed = Duration::from_secs(3600);

        let result = is_access_token_expired(expires_in, elapsed);

        assert_eq!(result, Some(true));
    }

    #[test]
    fn should_expire_token_after_lifetime() {
        let expires_in = Some(Duration::from_secs(3600));
        let elapsed = Duration::from_secs(3601);

        let result = is_access_token_expired(expires_in, elapsed);

        assert_eq!(result, Some(true));
    }

    #[test]
    fn should_return_unknown_when_lifetime_missing() {
        let expires_in = None;
        let elapsed = Duration::from_secs(5000);

        let result = is_access_token_expired(expires_in, elapsed);

        assert_eq!(result, None);
    }

    #[test]
    fn should_expire_token_with_zero_lifetime() {
        let expires_in = Some(Duration::from_secs(0));
        let elapsed = Duration::from_secs(0);

        let result = is_access_token_expired(expires_in, elapsed);

        assert_eq!(result, Some(true));
    }

    #[test]
    fn should_use_new_refresh_token() {
        let original = create_test_token(
            "access-a",
            Some("refresh-r1"),
            Some(Duration::from_secs(1800)),
        );
        let refreshed = create_test_token(
            "access-b",
            Some("refresh-r2"),
            Some(Duration::from_secs(1800)),
        );

        let result = merge_token_response(&original, refreshed);

        assert_eq!(
            result.refresh_token().map(|rt| rt.secret().as_str()),
            Some("refresh-r2")
        );
    }

    #[test]
    fn should_preserve_original_refresh_token() {
        let original = create_test_token(
            "access-a",
            Some("refresh-r1"),
            Some(Duration::from_secs(3600)),
        );

        let refreshed = create_test_token("access-b", None, Some(Duration::from_secs(1800)));
        let result = merge_token_response(&original, refreshed);

        assert_eq!(
            result.refresh_token().map(|rt| rt.secret().as_str()),
            Some("refresh-r1")
        );
    }

    #[test]
    fn should_accept_new_refresh_token_when_original_missing() {
        let original = create_test_token("access-a", None, Some(Duration::from_secs(3600)));
        let refreshed = create_test_token(
            "access-b",
            Some("refresh-r2"),
            Some(Duration::from_secs(1800)),
        );
        let result = merge_token_response(&original, refreshed);

        assert_eq!(
            result.refresh_token().map(|rt| rt.secret().as_str()),
            Some("refresh-r2")
        );
    }

    #[test]
    fn should_keep_refresh_token_missing_when_both_missing() {
        let original = create_test_token("access-a", None, Some(Duration::from_secs(3600)));
        let refreshed = create_test_token("access-b", None, Some(Duration::from_secs(1800)));
        let result = merge_token_response(&original, refreshed);

        assert_eq!(result.refresh_token().map(|rt| rt.secret().as_str()), None);
    }

    #[test]
    fn should_use_new_access_token() {
        let original = create_test_token(
            "access-a",
            Some("refresh-r1"),
            Some(Duration::from_secs(3600)),
        );
        let refreshed = create_test_token("access-b", Some("refresh-r2"), None);
        let result = merge_token_response(&original, refreshed);

        assert_eq!(result.access_token().secret().as_str(), "access-b");
    }

    #[test]
    fn should_use_new_expiration() {
        let original = create_test_token(
            "access-a",
            Some("refresh-r1"),
            Some(Duration::from_secs(3600)),
        );
        let refreshed = create_test_token(
            "access-b",
            Some("refresh-r2"),
            Some(Duration::from_secs(1800)),
        );
        let result = merge_token_response(&original, refreshed);

        assert_eq!(result.expires_in(), Some(Duration::from_secs(1800)));
    }

    #[test]
    fn should_keep_expiration_unknown_when_new_lifetime_missing() {
        let original = create_test_token(
            "access-a",
            Some("refresh-r1"),
            Some(Duration::from_secs(3600)),
        );
        let refreshed = create_test_token("access-b", Some("refresh-r2"), None);
        let result = merge_token_response(&original, refreshed);

        assert_eq!(result.expires_in(), None);
    }

    #[test]
    fn should_reuse_valid_token_with_refresh_token() {
        let expired = Some(false);
        let has_refresh_token = true;

        let result = determine_refresh_decision(expired, has_refresh_token);

        assert_eq!(result, RefreshDecision::Reuse);
    }

    #[test]
    fn should_reuse_valid_token_without_refresh_token() {
        let expired = Some(false);
        let has_refresh_token = false;

        let result = determine_refresh_decision(expired, has_refresh_token);

        assert_eq!(result, RefreshDecision::Reuse);
    }

    #[test]
    fn should_refresh_expired_token_with_refresh_token() {
        let expired = Some(true);
        let has_refresh_token = true;

        let result = determine_refresh_decision(expired, has_refresh_token);

        assert_eq!(result, RefreshDecision::Refresh);
    }

    #[test]
    fn should_require_reauthorization_when_refresh_token_missing() {
        let expired = Some(true);
        let has_refresh_token = false;

        let result = determine_refresh_decision(expired, has_refresh_token);

        assert_eq!(result, RefreshDecision::Reauthorize);
    }

    #[test]
    fn should_reuse_unknown_token_with_refresh_token() {
        let expired = None;
        let has_refresh_token = true;

        let result = determine_refresh_decision(expired, has_refresh_token);

        assert_eq!(result, RefreshDecision::ReuseUnknown);
    }

    #[test]
    fn should_reuse_unknown_token_without_refresh_token() {
        let expired = None;
        let has_refresh_token = false;

        let result = determine_refresh_decision(expired, has_refresh_token);

        assert_eq!(result, RefreshDecision::ReuseUnknown);
    }
}
