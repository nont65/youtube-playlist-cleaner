use anyhow::{Context, Result};
use axum::{
    Router,
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use serde::Deserialize;
use std::sync::Arc;
use tokio::{
    net::TcpListener,
    sync::{Mutex, oneshot},
};

#[derive(Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

#[derive(Clone)]
struct CallbackState {
    expected_state: String,
    sender: Arc<Mutex<Option<oneshot::Sender<Result<String>>>>>,
}

fn validate_callback(query: &CallbackQuery, expected_state: &str) -> Result<String> {
    anyhow::ensure!(
        query.state.as_deref() == Some(expected_state),
        "OAuth state mismatch"
    );

    anyhow::ensure!(
        query.error.is_none(),
        "Google authorization was denied or failed",
    );

    let code = query
        .code
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .context("Authorization code is missing")?;

    Ok(code.to_owned())
}

async fn callback_handler(
    State(state): State<CallbackState>,
    Query(query): Query<CallbackQuery>,
) -> impl IntoResponse {
    if query.state.as_deref() != Some(state.expected_state.as_str()) {
        return (StatusCode::BAD_REQUEST, "Invalid OAuth callback.");
    }

    let result = validate_callback(&query, &state.expected_state);

    let success = result.is_ok();

    let mut sender = state.sender.lock().await;

    if let Some(sender) = sender.take() {
        let _ = sender.send(result);
    } else {
        return (StatusCode::BAD_REQUEST, "OAuth callback already processed.");
    }

    if success {
        (
            StatusCode::OK,
            "Authorization received. Return to your terminal.",
        )
    } else {
        (
            StatusCode::BAD_REQUEST,
            "Authorization failed. Return to your terminal.",
        )
    }
}

pub async fn receive_authorization_code(
    listener: TcpListener,
    expected_state: String,
) -> Result<String> {
    let (sender, receiver) = oneshot::channel();

    let state = CallbackState {
        expected_state,
        sender: Arc::new(Mutex::new(Some(sender))),
    };

    let app = Router::new()
        .route("/", get(callback_handler))
        .with_state(state);

    let (shutdown_sender, shutdown_receiver) = oneshot::channel::<()>();

    let server = axum::serve(listener, app).with_graceful_shutdown(async move {
        let _ = shutdown_receiver.await;
    });

    let server_task = tokio::spawn(async move { server.await });

    let received = receiver.await;

    let _ = shutdown_sender.send(());

    server_task
        .await
        .context("Callback server task failed")?
        .context("Callback server failed")?;

    received.context("OAuth callback channel closed")?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_query() -> CallbackQuery {
        CallbackQuery {
            code: Some(String::from("test-code")),
            state: Some(String::from("test-state")),
            error: None,
        }
    }

    #[test]
    fn should_accept_valid_callback() -> Result<()> {
        let query = valid_query();

        let code = validate_callback(&query, "test-state")?;

        assert_eq!(code, "test-code");

        Ok(())
    }

    #[test]
    fn should_reject_mismatched_state() {
        let query = valid_query();

        let result = validate_callback(&query, "wrong-state");

        assert!(result.is_err());
    }

    #[test]
    fn should_reject_missing_state() {
        let mut query = valid_query();

        query.state = None;

        let result = validate_callback(&query, "test-state");

        assert!(result.is_err());
    }

    #[test]
    fn should_reject_missing_code() {
        let mut query = valid_query();

        query.code = None;

        let result = validate_callback(&query, "test-state");

        assert!(result.is_err());
    }

    #[test]
    fn should_reject_authorization_error() {
        let mut query = valid_query();

        query.code = None;

        query.error = Some(String::from("access_denied"));

        let result = validate_callback(&query, "test-state");

        assert!(result.is_err());
    }

    #[test]
    fn should_reject_empty_code() {
        let mut query = valid_query();

        query.code = Some(String::new());

        let error = validate_callback(&query, "test-state")
            .expect_err("Expected empty code to be rejected");

        assert_eq!(error.to_string(), "Authorization code is missing");
    }

    #[test]
    fn should_reject_whitespace_code() {
        let mut query = valid_query();

        query.code = Some(String::from("   "));

        let error = validate_callback(&query, "test-state")
            .expect_err("Expected whitespace code to be rejected");

        assert_eq!(error.to_string(), "Authorization code is missing");
    }

    #[test]
    fn should_reject_empty_state() {
        let mut query = valid_query();

        query.state = Some(String::new());

        let error = validate_callback(&query, "test-state")
            .expect_err("Expected empty state to be rejected");

        assert_eq!(error.to_string(), "OAuth state mismatch");
    }

    #[test]
    fn should_reject_error_even_with_code() {
        let mut query = valid_query();

        query.error = Some(String::from("access_denied"));

        let error = validate_callback(&query, "test-state")
            .expect_err("Expected error even with code to be rejected");

        assert_eq!(
            error.to_string(),
            "Google authorization was denied or failed"
        );
    }
}
