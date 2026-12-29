use crate::app::state::AppState;
use crate::model::server_message::ServerMessage;
use axum::routing::get;
use axum::{Json, Router};
use std::sync::LazyLock;

// Served straight from the file: nothing in the database refers to a server message.
static SERVER_MESSAGES: LazyLock<Vec<ServerMessage>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/server_messages.json"))
        .expect("Failed to parse server_messages.json")
});

pub fn routes() -> Router<AppState> {
    // Parsed at startup, so a broken file fails the deploy rather than a request.
    LazyLock::force(&SERVER_MESSAGES);

    Router::new().route("/api/chat/server-messages", get(server_messages))
}

async fn server_messages() -> Json<&'static [ServerMessage]> {
    Json(&SERVER_MESSAGES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_real_file() {
        assert!(!SERVER_MESSAGES.is_empty());
    }
}
