use axum::http::{HeaderMap, StatusCode};
use serde_json::{Map, Value};

use crate::config::{INVITE_EXPIRATION_DAYS, OTP_EXPIRATION_MINUTES};
use crate::error::{AppError, AppResult};
use crate::json::js_number_string;
use crate::notify::send_ntfy_notification;
use crate::state::AppState;

const RESEND_URL: &str = "https://api.resend.com/emails";
const FROM: &str = "BirdPlan.app <support@birdplan.app>";
const QUOTA_NOTIFY_BUCKETS: [f64; 6] = [0.5, 0.7, 0.8, 0.9, 0.95, 1.0];
const RESEND_DAILY_LIMIT: f64 = 100.0;
const RESEND_MONTHLY_LIMIT: f64 = 3000.0;

pub struct Email<'a> {
    pub to: &'a str,
    pub subject: &'a str,
    pub html: &'a str,
    pub reply_to: Option<&'a str>,
}

fn crossed_quota_bucket(used: f64, limit: f64) -> Option<f64> {
    if !used.is_finite() {
        return None;
    }
    let used_before = used - 1.0;
    QUOTA_NOTIFY_BUCKETS.into_iter().find(|bucket| {
        let threshold = (limit * bucket).ceil();
        used_before < threshold && used >= threshold
    })
}

fn header_number(headers: Option<&HeaderMap>, name: &str) -> f64 {
    let Some(value) = headers
        .and_then(|h| h.get(name))
        .and_then(|v| v.to_str().ok())
    else {
        return f64::NAN;
    };
    let value = value.trim();
    if value.is_empty() {
        0.0
    } else {
        value.parse().unwrap_or(f64::NAN)
    }
}

async fn notify_quota_usage(state: &AppState, label: &str, used: f64, limit: f64) {
    let Some(crossed) = crossed_quota_bucket(used, limit) else {
        return;
    };
    send_ntfy_notification(
        state,
        "⚠️ BirdPlan email quota",
        &format!(
            "{label} email quota crossed {}% — {}/{} sent.",
            js_number_string(crate::utils::js_round(crossed * 100.0)),
            js_number_string(used),
            js_number_string(limit)
        ),
    )
    .await;
}

async fn notify_quotas(state: &AppState, headers: Option<&HeaderMap>) {
    let daily = header_number(headers, "x-resend-daily-quota");
    let monthly = header_number(headers, "x-resend-monthly-quota");
    notify_quota_usage(state, "Daily", daily, RESEND_DAILY_LIMIT).await;
    notify_quota_usage(state, "Monthly", monthly, RESEND_MONTHLY_LIMIT).await;
}

pub async fn send_email(state: &AppState, email: Email<'_>) -> AppResult<()> {
    if state.config.is_dev {
        tracing::info!(
            "\n📧 [dev] email not sent\n  to: {}\n  subject: {}\n  body: {}\n",
            email.to,
            email.subject,
            email.html
        );
        return Ok(());
    }

    let mut body = Map::new();
    body.insert("from".into(), FROM.into());
    body.insert("to".into(), email.to.into());
    body.insert("subject".into(), email.subject.into());
    body.insert("html".into(), email.html.into());
    if let Some(reply_to) = email.reply_to {
        body.insert("reply_to".into(), reply_to.into());
    }

    let result = state
        .http
        .post(RESEND_URL)
        .bearer_auth(&state.config.resend_api_key)
        .json(&Value::Object(body))
        .send()
        .await;

    let error = match result {
        Ok(response) => {
            notify_quotas(state, Some(response.headers())).await;
            let status = response.status();
            if status.is_success() {
                None
            } else {
                let detail = response.text().await.unwrap_or_default();
                Some(format!("{status} {detail}"))
            }
        }
        Err(err) => {
            notify_quotas(state, None).await;
            Some(err.without_url().to_string())
        }
    };

    if let Some(error) = error {
        tracing::error!("[resend] failed to send email to {}: {error}", email.to);
        return Err(AppError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "We're unable to send emails right now. Please try again in a few minutes.",
        ));
    }
    Ok(())
}

pub fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub async fn send_invite_email(
    state: &AppState,
    trip_name: &str,
    from_name: &str,
    email: &str,
    url: &str,
) -> AppResult<()> {
    let subject = format!("{from_name} has invited you to join {trip_name}");
    let html = format!(
        "Hello,<br /><br />{} invited you to join their trip called '{}'.<br /><br /><a href=\"{url}\">Accept Invite</a><br /><br />This invite expires in {INVITE_EXPIRATION_DAYS} days.",
        escape_html(from_name),
        escape_html(trip_name)
    );
    send_email(
        state,
        Email {
            to: email,
            subject: &subject,
            html: &html,
            reply_to: Some(email),
        },
    )
    .await
}

pub async fn send_otp_email(state: &AppState, email: &str, code: &str) -> AppResult<()> {
    let subject = format!("Your BirdPlan.app verification code: {code}");
    let html = format!(
        "Hello,<br /><br />Your BirdPlan.app verification code is:<br /><br /><div style=\"font-size:28px;font-weight:bold;letter-spacing:4px;\">{code}</div><br />This code expires in {OTP_EXPIRATION_MINUTES} minutes. If you didn't request it, you can safely ignore this email."
    );
    send_email(
        state,
        Email {
            to: email,
            subject: &subject,
            html: &html,
            reply_to: None,
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quota_buckets_match_node() {
        assert_eq!(crossed_quota_bucket(50.0, 100.0), Some(0.5));
        assert_eq!(crossed_quota_bucket(51.0, 100.0), None);
        assert_eq!(crossed_quota_bucket(70.0, 100.0), Some(0.7));
        assert_eq!(crossed_quota_bucket(71.0, 100.0), None);
        assert_eq!(crossed_quota_bucket(f64::NAN, 100.0), None);
        assert_eq!(crossed_quota_bucket(3000.0, 3000.0), Some(1.0));
    }
}
