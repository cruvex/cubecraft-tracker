use crate::app::state::AppState;
use crate::model::chest::DecorativeChest;
use axum::routing::get;
use axum::{Json, Router};
use std::sync::LazyLock;

// Served straight from the file: nothing in the database refers to a chest.
static DECORATIVE_CHESTS: LazyLock<Vec<DecorativeChest>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/decorative_chests.json"))
        .expect("Failed to parse decorative_chests.json")
});

pub fn routes() -> Router<AppState> {
    // Parsed at startup, so a broken file fails the deploy rather than a request.
    LazyLock::force(&DECORATIVE_CHESTS);

    Router::new().route("/api/lobby/decorative-chests", get(decorative_chests))
}

async fn decorative_chests() -> Json<&'static [DecorativeChest]> {
    Json(&DECORATIVE_CHESTS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_real_file() {
        assert!(!DECORATIVE_CHESTS.is_empty());
    }
}
