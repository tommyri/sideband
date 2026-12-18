//! Static browser handoff for invitations issued on a verified HTTPS origin.
//! No invite or server data is read here. The desktop validates public TLS
//! independently even if a guest bypasses a browser certificate warning.

use std::sync::LazyLock;

use axum::{
    Router,
    http::{HeaderValue, StatusCode, Uri, header},
    response::{Html, IntoResponse},
    routing::get,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

use crate::config::TlsMode;

const TEMPLATE: &str = include_str!("join.html");
// Only the paired build can supply a download link. No HTTP request or
// invitation value participates in rendering the page or its policy.
static PAGE: LazyLock<String> = LazyLock::new(|| {
    let attribute = crate::install::release()
        .map(|release| format!(r#"href="{}""#, release.url))
        .unwrap_or_default();
    TEMPLATE.replacen("data-install-link", &attribute, 1)
});

// Authorize exactly the embedded code and styles. In particular, no other
// resource on this origin (such as an upload) may read the private fragment.
static POLICY: LazyLock<HeaderValue> = LazyLock::new(|| {
    let hash = |start, end| {
        let (_, rest) = PAGE.split_once(start).expect("embedded opening tag");
        let (body, _) = rest.split_once(end).expect("embedded closing tag");
        STANDARD.encode(Sha256::digest(body))
    };
    HeaderValue::from_str(&format!(
        "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'; \
         script-src 'sha256-{}'; style-src 'sha256-{}'",
        hash("<script>", "</script>"),
        hash("<style>", "</style>"),
    ))
    .expect("ASCII policy with base64 digests")
});

pub(crate) fn router(mode: TlsMode) -> Router {
    match mode {
        TlsMode::SelfSigned => Router::new(),
        TlsMode::Acme | TlsMode::Files => Router::new().route("/join", get(landing)),
    }
}

async fn landing(uri: Uri) -> Result<impl IntoResponse, StatusCode> {
    if uri.query().is_some() {
        return Err(StatusCode::BAD_REQUEST);
    }
    Ok((
        [(header::CONTENT_SECURITY_POLICY, POLICY.clone())],
        Html(PAGE.as_str()),
    ))
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        http::Request,
        response::Response,
    };
    use tower::ServiceExt as _;

    use super::*;
    use crate::http::hardening;

    async fn request(mode: TlsMode, method: &str, uri: &str) -> Response {
        hardening::harden(router(mode))
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header(header::HOST, "untrusted.example")
                    .header("x-forwarded-host", "different.example")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn handoff_is_static_and_private() {
        for mode in [TlsMode::Acme, TlsMode::Files] {
            let response = request(mode, "GET", "/join").await;
            assert_eq!(response.status(), StatusCode::OK);
            let headers = response.headers();
            assert_eq!(headers[header::CONTENT_TYPE], "text/html; charset=utf-8");
            assert_eq!(headers[header::CACHE_CONTROL], "no-store");
            assert_eq!(headers[header::REFERRER_POLICY], "no-referrer");
            assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY");
            assert!(!headers.contains_key(header::LOCATION));
            assert!(!headers.contains_key(header::SET_COOKIE));
            let csp = headers[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
            assert!(csp.contains("default-src 'none'"));
            assert!(csp.contains("frame-ancestors 'none'"));
            assert!(csp.contains("script-src 'sha256-"));
            assert!(csp.contains("style-src 'sha256-"));
            assert!(!csp.contains("unsafe-inline"));
            assert!(!csp.contains("'self'"));
            let body = to_bytes(response.into_body(), PAGE.len()).await.unwrap();
            assert_eq!(body, PAGE.as_str());
            let link = crate::install::release().map(|r| format!(r#"href="{}""#, r.url));
            assert_eq!(PAGE.contains("href=\""), link.is_some());
            if let Some(link) = link {
                assert!(PAGE.contains(&link));
            }
            assert!(!PAGE.contains("data-install-link"));
        }
        let preview = request(TlsMode::Acme, "HEAD", "/join").await;
        assert_eq!(preview.status(), StatusCode::OK);
        assert!(to_bytes(preview.into_body(), 0).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn other_requests_stay_sandboxed() {
        for (mode, method, uri, status) in [
            (TlsMode::SelfSigned, "GET", "/join", StatusCode::NOT_FOUND),
            (
                TlsMode::Acme,
                "GET",
                "/join?host=other",
                StatusCode::BAD_REQUEST,
            ),
            (TlsMode::Files, "GET", "/join/other", StatusCode::NOT_FOUND),
            (
                TlsMode::Files,
                "POST",
                "/join",
                StatusCode::METHOD_NOT_ALLOWED,
            ),
        ] {
            let response = request(mode, method, uri).await;
            assert_eq!(response.status(), status);
            assert_eq!(
                response.headers()[header::CONTENT_SECURITY_POLICY],
                hardening::CSP
            );
            assert!(!response.headers().contains_key(header::LOCATION));
        }
    }
}
