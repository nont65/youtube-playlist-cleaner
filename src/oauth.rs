use anyhow::{Context, Result};
use oauth2::{
    AuthType, AuthUrl, AuthorizationCode, ClientId, ClientSecret, CsrfToken, PkceCodeChallenge,
    RedirectUrl, Scope, TokenResponse, TokenUrl, basic::BasicClient, reqwest,
};
use std::time::Duration;
use tokio::net::TcpListener;

use crate::auth::GoogleCredentials;
use crate::callback::receive_authorization_code;

const YOUTUBE_SCOPE: &str = "https://www.googleapis.com/auth/youtube.force-ssl";

const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";

const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";

pub async fn login(
    credentials: GoogleCredentials,
    timeout_secs: u64,
    no_browser: bool,
) -> Result<()> {
    // Create a local callback listener.
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .context("Failed to bind OAuth callback server")?;

    let port = listener.local_addr()?.port();

    let redirect_uri = format!("http://127.0.0.1:{port}/");

    // Configure the OAuth client.
    let client = BasicClient::new(ClientId::new(credentials.installed.client_id))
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
    let token = client
        .exchange_code(AuthorizationCode::new(code))
        .set_pkce_verifier(pkce_verifier)
        .request_async(&http_client)
        .await
        .map_err(|_| anyhow::anyhow!("Google token exchange failed"))?;

    anyhow::ensure!(
        !token.access_token().secret().is_empty(),
        "Google returned an empty access token"
    );

    println!("Google authorization successful.");
    println!("Access token received.");
    println!("Token storage is not enabled yet.");

    Ok(())
}
