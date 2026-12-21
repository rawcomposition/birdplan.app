use std::any::TypeId;
use std::convert::Infallible;
use std::sync::LazyLock;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::{FromRequest, FromRequestParts, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header, request::Parts};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use regex::Regex;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::config::{OUTBOUND_CONNECT_TIMEOUT, OUTBOUND_TIMEOUT};
use crate::error::{AppError, AppResult};
use crate::state::SharedState;

const ALLOWED_METHODS: &str = "GET,HEAD,PUT,POST,DELETE,PATCH";

static HEADER_LIST_SEPARATOR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s*,\s*").unwrap());

pub struct JsonBody<T>(pub T);

impl<T, S> FromRequest<S> for JsonBody<T>
where
    T: DeserializeOwned + 'static,
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let bytes = Bytes::from_request(req, state)
            .await
            .map_err(|err| AppError::new(err.status(), err.body_text()))?;
        parse_json(&bytes).map(JsonBody)
    }
}

pub fn parse_json<T: DeserializeOwned + 'static>(bytes: &[u8]) -> AppResult<T> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|err| AppError::internal(format!("Invalid JSON body: {err}")))?;
    let value = match value {
        Value::Array(_) | Value::String(_) | Value::Number(_) | Value::Bool(_)
            if TypeId::of::<T>() != TypeId::of::<Value>() =>
        {
            Value::Object(Map::new())
        }
        value => value,
    };
    serde_json::from_value(value)
        .map_err(|err| AppError::internal(format!("Invalid JSON body: {err}")))
}

pub fn query_param(query: Option<&str>, key: &str) -> Option<String> {
    url::form_urlencoded::parse(query?.as_bytes())
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.into_owned())
}

pub fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|ip| !ip.is_empty())
        .unwrap_or("unknown")
        .to_string()
}

pub struct ClientIp(pub String);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(client_ip(&parts.headers)))
    }
}

pub struct UserAgent(pub Option<String>);

impl<S: Send + Sync> FromRequestParts<S> for UserAgent {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(
            parts
                .headers
                .get(header::USER_AGENT)
                .and_then(|value| value.to_str().ok())
                .map(str::to_string),
        ))
    }
}

pub fn empty() -> Json<Value> {
    Json(json!({}))
}

pub fn not_found_response() -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "message": "Not Found" })),
    )
        .into_response()
}

pub async fn not_found() -> Response {
    not_found_response()
}

// axum drops a handler when its client disconnects; Node ran every handler to the end, and
// the multi-statement writes ported from it rely on that.
pub async fn run_to_completion(request: Request, next: Next) -> Response {
    match tokio::spawn(next.run(request)).await {
        Ok(response) => response,
        Err(err) => AppError::internal(format!("Request handler failed: {err}")).into_response(),
    }
}

pub fn outbound_client() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .connect_timeout(OUTBOUND_CONNECT_TIMEOUT)
        .timeout(OUTBOUND_TIMEOUT)
}

pub async fn method_not_allowed_as_not_found(request: Request, next: Next) -> Response {
    let response = next.run(request).await;
    if response.status() == StatusCode::METHOD_NOT_ALLOWED {
        not_found_response()
    } else {
        response
    }
}

pub async fn cors(State(state): State<SharedState>, request: Request, next: Next) -> Response {
    let Some(origins) = &state.config.cors_origins else {
        return next.run(request).await;
    };
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let allowed_origin = origins.contains(&origin).then_some(origin);
    let is_preflight = request.method() == Method::OPTIONS;
    let requested_headers = request
        .headers()
        .get(header::ACCESS_CONTROL_REQUEST_HEADERS)
        .and_then(|v| v.to_str().ok())
        .filter(|v| !v.is_empty())
        .map(|v| {
            HEADER_LIST_SEPARATOR_RE
                .split(v)
                .collect::<Vec<_>>()
                .join(",")
        });

    let mut response = if is_preflight {
        let mut preflight = Response::new(Body::empty());
        *preflight.status_mut() = StatusCode::NO_CONTENT;
        preflight
    } else {
        next.run(request).await
    };

    let headers = response.headers_mut();
    if let Some(origin) = allowed_origin.and_then(|o| HeaderValue::from_str(&o).ok()) {
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin);
    }
    headers.append(header::VARY, HeaderValue::from_static("Origin"));
    if is_preflight {
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static(ALLOWED_METHODS),
        );
        if let Some(value) = requested_headers.and_then(|v| HeaderValue::from_str(&v).ok()) {
            headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, value);
            headers.append(
                header::VARY,
                HeaderValue::from_static("Access-Control-Request-Headers"),
            );
        }
        headers.remove(header::CONTENT_LENGTH);
        headers.remove(header::CONTENT_TYPE);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_ip_uses_first_forwarded_address() {
        let mut headers = HeaderMap::new();
        assert_eq!(client_ip(&headers), "unknown");
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static(" 1.2.3.4 , 5.6.7.8"),
        );
        assert_eq!(client_ip(&headers), "1.2.3.4");
    }

    #[derive(Debug, serde::Deserialize)]
    struct Input {
        code: Option<Value>,
    }

    #[test]
    fn struct_bodies_read_non_objects_as_empty_objects() {
        for body in ["[]", "[\"a\"]", "\"x\"", "5", "true"] {
            let input: Input = parse_json(body.as_bytes()).unwrap();
            assert!(input.code.is_none(), "{body}");
        }
        let input: Input = parse_json(br#"{"code": 1}"#).unwrap();
        assert_eq!(input.code, Some(json!(1)));
        assert!(parse_json::<Input>(b"null").is_err());
        assert!(parse_json::<Input>(b"not json").is_err());
        assert_eq!(parse_json::<Value>(b"[1]").unwrap(), json!([1]));
        assert_eq!(parse_json::<Value>(b"null").unwrap(), Value::Null);
    }

    #[test]
    fn query_param_returns_first_decoded_value() {
        assert_eq!(query_param(None, "a"), None);
        assert_eq!(query_param(Some("a=1&a=2"), "a"), Some("1".into()));
        assert_eq!(query_param(Some("b=x+y%21"), "b"), Some("x y!".into()));
        assert_eq!(query_param(Some(""), "a"), None);
    }
}
