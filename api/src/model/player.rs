use crate::web::params::iso;
use chrono::{DateTime, Utc};
use serde::Serialize;
use tokio_postgres::Row;

#[derive(Serialize)]
pub struct PlayerMatch {
    pub uuid: String,
    pub ign: String,
}

impl From<&Row> for PlayerMatch {
    fn from(row: &Row) -> Self {
        Self {
            uuid: row.get("player_uuid"),
            ign: row.get("player_ign"),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerGame {
    pub game_id: i32,
    pub score: i32,
    pub position: i32,
    pub timestamp: Option<String>,
}

impl From<&Row> for PlayerGame {
    fn from(row: &Row) -> Self {
        Self {
            game_id: row.get("game_id"),
            score: row.get("score"),
            position: row.get("position"),
            timestamp: row.get::<_, Option<DateTime<Utc>>>("timestamp").map(iso),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerLeaderboards {
    pub player: String,
    pub ign: String,
    pub games: Vec<PlayerGame>,
    pub matched_ign: String,
    /// The profile the cubecraft-plus mod last saw; null if it never saw the player.
    pub profile: Option<ObservedProfile>,
}

/// A player's latest `player_observations` row.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservedProfile {
    /// The name in game, which can be newer than the one the leaderboards last had.
    pub name: String,
    pub ranks: Vec<String>,
    pub legacy: bool,
    pub global_level: i32,
    /// When the profile last changed.
    pub since: String,
    pub last_seen: String,
    #[serde(skip)]
    pub last_seen_at: DateTime<Utc>,
}

impl From<&Row> for ObservedProfile {
    fn from(row: &Row) -> Self {
        let last_seen_at = row.get("last_seen");
        Self {
            name: row.get("name"),
            ranks: row.get("ranks"),
            legacy: row.get("legacy"),
            global_level: row.get("global_level"),
            since: iso(row.get::<_, DateTime<Utc>>("first_seen")),
            last_seen: iso(last_seen_at),
            last_seen_at,
        }
    }
}
