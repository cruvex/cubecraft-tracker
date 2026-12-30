use crate::app::error::{AppError, Result};
use crate::app::state::AppState;
use crate::model::observation::{MAX_BATCH, ObservationSummary, RawObservation};
use crate::service::ObservationService;
use crate::web::auth::ModAuth;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::routing::post;
use axum::{Json, Router};
use chrono::Utc;
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/observations", post(record_observations))
}

/// Player profiles seen by the cubecraft-plus mod, which has to be signed in. A body that is not a JSON array, or is too
/// large, is a 400; an entry that is malformed or has no valid uuid is skipped and counted.
async fn record_observations(
    auth: ModAuth,
    State(observations): State<ObservationService>,
    body: core::result::Result<Json<Vec<Value>>, JsonRejection>,
) -> Result<Json<ObservationSummary>> {
    let Json(entries) =
        body.map_err(|_| AppError::BadRequest("Expected a JSON array of observations"))?;

    if entries.len() > MAX_BATCH {
        return Err(AppError::BadRequest("Too many observations in one request"));
    }

    let received = entries.len();
    let now = Utc::now();
    // Each entry is parsed on its own so one bad entry does not cost the rest of the batch.
    let valid: Vec<_> = entries
        .into_iter()
        .filter_map(|entry| serde_json::from_value::<RawObservation>(entry).ok())
        .filter_map(|entry| entry.validate(now))
        .collect();
    let skipped = received - valid.len();

    let summary = observations.record(auth.player_uuid, valid).await?;

    Ok(Json(ObservationSummary {
        received,
        skipped,
        ..summary
    }))
}
