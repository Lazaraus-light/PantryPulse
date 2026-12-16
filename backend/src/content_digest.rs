//! Checks uploads against the SHA-256 hash in their `Content-Digest` header
//! (RFC 9530), so a changed or damaged upload is refused before it is stored.
//!
//! This detects accidents. It doesn't replace TLS: whoever can change the body
//! of an unprotected request can also change the hash.

use axum::{
    body::{Body, Bytes},
    extract::{FromRequest, Request},
    http::HeaderMap,
    response::{IntoResponse, Response},
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

use crate::error::AppError;

pub const CONTENT_DIGEST: &str = "content-digest";

/// Like [`Json`], but refuses a body that doesn't match its `Content-Digest`.
///
/// A request without a SHA-256 hash is accepted, because apps from before this
/// check don't send one.
pub struct VerifiedJson<T>(pub T);

impl<T, S> FromRequest<S> for VerifiedJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = Response;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        let expected = sha256_from_headers(request.headers()).map_err(IntoResponse::into_response)?;
        let (parts, body) = request.into_parts();
        let bytes = Bytes::from_request(Request::from_parts(parts.clone(), body), state)
            .await
            .map_err(IntoResponse::into_response)?;

        if expected.is_some_and(|expected| Sha256::digest(&bytes).as_slice() != expected) {
            return Err(AppError::bad_request(
                "the data was changed or damaged on the way to the server; nothing was saved",
            )
            .into_response());
        }

        let request = Request::from_parts(parts, Body::from(bytes));
        let Json(payload) = Json::from_request(request, state)
            .await
            .map_err(IntoResponse::into_response)?;
        Ok(Self(payload))
    }
}

/// The `sha-256` member of the header, which is a list such as
/// `sha-256=:<base64>:, sha-512=:<base64>:`. Other algorithms are ignored.
fn sha256_from_headers(headers: &HeaderMap) -> Result<Option<Vec<u8>>, AppError> {
    let invalid = || AppError::bad_request("the Content-Digest header is not valid");

    let mut digest = None;
    for header in headers.get_all(CONTENT_DIGEST) {
        for member in header.to_str().map_err(|_| invalid())?.split(',') {
            let Some(value) = member.trim().strip_prefix("sha-256=") else {
                continue;
            };
            let value = value.split(';').next().unwrap_or_default().trim_end();
            let bytes = value
                .strip_prefix(':')
                .and_then(|value| value.strip_suffix(':'))
                .and_then(|value| STANDARD.decode(value).ok())
                .filter(|bytes| bytes.len() == 32)
                .ok_or_else(invalid)?;
            digest = Some(bytes);
        }
    }
    Ok(digest)
}

#[cfg(test)]
mod tests {
    use axum::{extract::DefaultBodyLimit, http::StatusCode, routing::post, Router};
    use tower::ServiceExt;

    use super::*;

    const BODY: &str = r#"{"value":7420}"#;
    /// `printf '{"value":7420}' | openssl dgst -sha256 -binary | base64`
    const BODY_SHA256: &str = "Ys39w71kcryHkd6/JsN4h72oNxsPeYw5fqoDPIc4eEU=";

    async fn send(body: &str, digests: &[&str]) -> StatusCode {
        let app = Router::new()
            .route("/", post(|VerifiedJson(_): VerifiedJson<serde_json::Value>| async {}))
            .layer(DefaultBodyLimit::max(64));
        let mut request = Request::post("/").header("content-type", "application/json");
        for digest in digests {
            request = request.header(CONTENT_DIGEST, *digest);
        }
        let request = request.body(Body::from(body.to_string())).expect("request should build");
        app.oneshot(request).await.expect("router should answer").status()
    }

    #[tokio::test]
    async fn accepts_a_matching_digest() {
        let digest = format!("sha-256=:{BODY_SHA256}:");
        assert_eq!(send(BODY, &[&digest]).await, StatusCode::OK);
        assert_eq!(send(BODY, &[&format!("sha-512=:AAAA:, {digest}")]).await, StatusCode::OK);
        assert_eq!(send(BODY, &["sha-512=:AAAA:", &digest]).await, StatusCode::OK);
        assert_eq!(send(BODY, &[&format!("{digest};note=1")]).await, StatusCode::OK);
    }

    #[tokio::test]
    async fn rejects_a_changed_body() {
        let digest = format!("sha-256=:{BODY_SHA256}:");
        assert_eq!(send(r#"{"value":7421}"#, &[&digest]).await, StatusCode::BAD_REQUEST);
        assert_eq!(send("", &[&digest]).await, StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn rejects_a_digest_it_cannot_read() {
        let without_colons = format!("sha-256={BODY_SHA256}");
        for digest in ["sha-256=", "sha-256=::", "sha-256=:not base64:", "sha-256=:AAAA:", &without_colons] {
            assert_eq!(send(BODY, &[digest]).await, StatusCode::BAD_REQUEST, "{digest}");
        }
    }

    #[tokio::test]
    async fn accepts_older_apps_that_send_no_sha256() {
        assert_eq!(send(BODY, &[]).await, StatusCode::OK);
        assert_eq!(send(BODY, &["sha-512=:AAAA:"]).await, StatusCode::OK);
    }

    #[tokio::test]
    async fn keeps_the_checks_of_the_json_extractor() {
        assert_eq!(send("not json", &[]).await, StatusCode::BAD_REQUEST);
        let too_large = format!("{{\"value\":\"{}\"}}", "a".repeat(64));
        assert_eq!(send(&too_large, &[]).await, StatusCode::PAYLOAD_TOO_LARGE);
    }
}
