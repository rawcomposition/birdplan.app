use serde_json::json;

use crate::state::AppState;

pub async fn send_ntfy_notification(state: &AppState, title: &str, message: &str) {
    let Some(topic) = &state.config.ntfy_topic else {
        return;
    };
    let body = json!({ "topic": topic, "title": title, "message": message }).to_string();
    let result = state.http.post("https://ntfy.sh").body(body).send().await;
    if let Err(err) = result {
        tracing::error!("[ntfy] failed to send notification: {}", err.without_url());
    }
}
