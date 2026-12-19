use axum::routing::post;
use axum::{Json, Router, extract::State};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::email::{Email, send_email};
use crate::error::{AppError, AppResult};
use crate::http::{ClientIp, JsonBody};
use crate::js;
use crate::state::SharedState;
use crate::turnstile::verify_turnstile;

const SPOOFED_BROWSERS: [&str; 6] = ["MSIE", "Trident", "Camino", "AOL", "BonEcho", "Cheshire"];

pub fn router() -> Router<SharedState> {
    Router::new().route("/", post(contact))
}

#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ContactRequest {
    #[ts(type = "string")]
    pub name: Option<Value>,
    #[ts(type = "string")]
    pub email: Option<Value>,
    #[serde(rename = "type")]
    #[ts(type = "string")]
    pub kind: Option<Value>,
    #[ts(type = "string")]
    pub message: Option<Value>,
    #[ts(
        type = "{ userAgent: string; screenWidth: number; screenHeight: number; userId: string }"
    )]
    pub browser_info: Option<Value>,
    #[ts(optional, type = "string")]
    pub turnstile_token: Option<Value>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ContactResponse {
    pub success: bool,
}

fn as_str<'a>(value: Option<&'a Value>, field: &str) -> AppResult<&'a str> {
    value
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::internal(format!("Contact field {field} is not a string")))
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn is_spam(email: &str, message: &str, user_agent: &str) -> bool {
    message.to_uppercase().contains("SEO")
        || email.split('.').count() > 5
        || (message.encode_utf16().count() > 20
            && !message
                .trim_matches(js::is_whitespace)
                .contains(js::is_whitespace))
        || SPOOFED_BROWSERS
            .iter()
            .any(|name| user_agent.contains(name))
}

async fn contact(
    State(state): State<SharedState>,
    ClientIp(ip): ClientIp,
    JsonBody(data): JsonBody<ContactRequest>,
) -> AppResult<Json<ContactResponse>> {
    let required = [&data.name, &data.email, &data.kind, &data.message];
    if !required.iter().all(|field| js::truthy(field.as_ref())) {
        return Err(AppError::bad_request("Missing required fields"));
    }

    let token = data.turnstile_token.as_ref().and_then(Value::as_str);
    verify_turnstile(&state, token, &ip).await?;

    let browser_field = |key: &str| data.browser_info.as_ref().and_then(|info| info.get(key));
    let user_agent = match browser_field("userAgent") {
        None | Some(Value::Null) => String::new(),
        value => js::to_string(value),
    };

    let message = as_str(data.message.as_ref(), "message")?;
    let email = as_str(data.email.as_ref(), "email")?;
    if is_spam(email, message, &user_agent) {
        return Ok(Json(ContactResponse { success: true }));
    }

    let name = as_str(data.name.as_ref(), "name")?;
    let kind = as_str(data.kind.as_ref(), "type")?;
    let screen_size = format!(
        "{}x{}",
        js::to_string(browser_field("screenWidth")),
        js::to_string(browser_field("screenHeight"))
    );
    let html = format!(
        "
    <p><strong>From:</strong> {} ({})</p>
    <p><strong>Type:</strong> {}</p>
    <p><strong>Message:</strong></p>
    <p>{}</p>
    <hr />
    <p><strong>User ID:</strong> {}</p>
    <p><strong>Browser:</strong> {}</p>
    <p><strong>Screen Size:</strong> {}</p>
  ",
        escape_html(name),
        escape_html(email),
        escape_html(kind),
        escape_html(message).replace('\n', "<br />"),
        escape_html(&js::to_string(browser_field("userId"))),
        escape_html(&js::to_string(browser_field("userAgent"))),
        escape_html(&screen_size),
    );

    let subject = format!("BirdPlan.app Message from {name}");
    send_email(
        &state,
        Email {
            to: "support@birdplan.app",
            subject: &subject,
            html: &html,
            reply_to: Some(email),
        },
    )
    .await?;

    Ok(Json(ContactResponse { success: true }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spam_rules_match_node() {
        assert!(is_spam("a@b.com", "Need seo help?", ""));
        assert!(is_spam("a.b.c.d.e@gmail.com", "hello there", ""));
        assert!(!is_spam("a.b.c.d@gmail.com", "hello there", ""));
        assert!(is_spam("a@b.com", "abcdefghijklmnopqrstuvwxyz", ""));
        assert!(is_spam("a@b.com", "  abcdefghijklmnopqrstu  ", ""));
        assert!(!is_spam("a@b.com", "  abcdefghijklmnop  ", ""));
        assert!(!is_spam("a@b.com", "abcdefghijklm nopqrstuvwxyz", ""));
        assert!(is_spam(
            "a@b.com",
            "hi",
            "Mozilla/4.0 (compatible; MSIE 6.0)"
        ));
    }
}
