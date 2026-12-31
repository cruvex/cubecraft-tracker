use crate::app::error::Result;
use crate::model::player::{ObservedProfile, PlayerGame, PlayerMatch};
use chrono::{DateTime, Utc};
use deadpool_postgres::Pool;
use std::collections::HashMap;
use uuid::Uuid;

/// A looked-up player: their uuid, and the name as stored if the lookup was by name.
pub struct ResolvedPlayer {
    pub uuid: String,
    pub ign: Option<String>,
}

/// The id as a dashed uuid, or `None` if it isn't one and can only be a name.
pub fn parse_uuid(id: &str) -> Option<String> {
    Uuid::try_parse(id).ok().map(|uuid| uuid.to_string())
}

#[derive(Clone)]
pub struct PlayerService {
    db_pool: Pool,
}

impl PlayerService {
    pub fn new(db_pool: Pool) -> Self {
        Self { db_pool }
    }

    /// Resolve an id which could be a uuid or an ign.
    pub async fn resolve(&self, id: &str) -> Result<Option<ResolvedPlayer>> {
        if let Some(uuid) = parse_uuid(id) {
            return Ok(Some(ResolvedPlayer { uuid, ign: None }));
        }

        let owner = self.ign_owner(id).await?;
        Ok(owner.map(|owner| ResolvedPlayer {
            uuid: owner.uuid,
            ign: Some(owner.ign),
        }))
    }

    /// A name the mod saw in game but no leaderboard has had: the player last seen with it.
    pub async fn observed_owner(&self, name: &str) -> Result<Option<ResolvedPlayer>> {
        let con = self.db_pool.get().await?;

        let stmt = con
            .prepare_cached(
                "SELECT player::text AS player_uuid, name
                 FROM player_observations
                 WHERE LOWER(name) = LOWER($1::text)
                 ORDER BY last_seen DESC
                 LIMIT 1",
            )
            .await?;

        Ok(con
            .query_opt(&stmt, &[&name])
            .await?
            .map(|row| ResolvedPlayer {
                uuid: row.get("player_uuid"),
                ign: Some(row.get("name")),
            }))
    }

    /// The profile the mod last saw the player with.
    pub async fn observed_profile(&self, uuid: &str) -> Result<Option<ObservedProfile>> {
        let con = self.db_pool.get().await?;

        let stmt = con
            .prepare_cached(
                "SELECT name, ranks, legacy, global_level, first_seen, last_seen
                 FROM player_observations
                 WHERE player = $1::text::uuid
                 ORDER BY first_seen DESC
                 LIMIT 1",
            )
            .await?;

        Ok(con
            .query_opt(&stmt, &[&uuid])
            .await?
            .as_ref()
            .map(ObservedProfile::from))
    }

    /// Batch ign to uuid (case-insensitive, latest wins), keyed by lowercased ign; misses are absent.
    pub async fn uuids_by_igns(&self, igns: &[String]) -> Result<HashMap<String, String>> {
        if igns.is_empty() {
            return Ok(HashMap::new());
        }

        let con = self.db_pool.get().await?;

        let lowered: Vec<String> = igns.iter().map(|ign| ign.to_lowercase()).collect();

        let stmt = con
            .prepare_cached(
                "SELECT DISTINCT ON (LOWER(player_ign))
                   LOWER(player_ign) AS ign,
                   player_uuid::text AS player_uuid
                 FROM ign_history
                 WHERE LOWER(player_ign) = ANY($1::text[])
                 ORDER BY LOWER(player_ign), id DESC",
            )
            .await?;

        Ok(con
            .query(&stmt, &[&lowered])
            .await?
            .iter()
            .map(|row| (row.get("ign"), row.get("player_uuid")))
            .collect())
    }

    /// The newest owner of a name, with the name spelled as stored.
    async fn ign_owner(&self, ign: &str) -> Result<Option<PlayerMatch>> {
        let con = self.db_pool.get().await?;

        // Escaped because `_` is an ILIKE wildcard and common in names.
        let pattern = ign
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_");

        let stmt = con
            .prepare_cached(
                "SELECT player_uuid::text AS player_uuid, player_ign
                 FROM ign_history
                 WHERE player_ign ILIKE $1::text
                 ORDER BY id DESC
                 LIMIT 1",
            )
            .await?;

        Ok(con
            .query_opt(&stmt, &[&pattern])
            .await?
            .as_ref()
            .map(PlayerMatch::from))
    }

    pub async fn ign_by_uuid(&self, uuid: &str) -> Result<Option<String>> {
        Ok(self.leaderboard_name(uuid).await?.map(|(name, _)| name))
    }

    /// The most recent name, from a leaderboard or seen in game.
    pub fn current_name(
        leaderboard: Option<(String, Option<DateTime<Utc>>)>,
        profile: Option<&ObservedProfile>,
    ) -> Option<String> {
        let observed = profile.map(|p| (p.name.clone(), Some(p.last_seen_at)));

        leaderboard
            .into_iter()
            .chain(observed)
            .max_by_key(|(_, seen)| *seen)
            .map(|(name, _)| name)
    }

    /// The player's newest leaderboard name, and when a leaderboard first had it.
    pub async fn leaderboard_name(
        &self,
        uuid: &str,
    ) -> Result<Option<(String, Option<DateTime<Utc>>)>> {
        let con = self.db_pool.get().await?;

        let stmt = con
            .prepare_cached(
                "SELECT id, player_ign
                 FROM ign_history
                 WHERE player_uuid = $1::text::uuid
                 ORDER BY id DESC
                 LIMIT 1",
            )
            .await?;

        Ok(con
            .query_opt(&stmt, &[&uuid])
            .await?
            .map(|row| (row.get("player_ign"), created_at(row.get("id")))))
    }

    /// The player's spot on each game's most recent leaderboard; games they're not on are left out.
    pub async fn leaderboards(&self, uuid: &str) -> Result<Vec<PlayerGame>> {
        let con = self.db_pool.get().await?;

        let stmt = con
            .prepare_cached(
                "SELECT p.game_id, games.last_read_at AS timestamp, p.score, p.position
                 FROM player_scores p
                 JOIN games ON games.id = p.game_id
                 WHERE p.player = $1::text::uuid AND p.last_seen IS NULL
                 ORDER BY p.position",
            )
            .await?;

        Ok(con
            .query(&stmt, &[&uuid])
            .await?
            .iter()
            .map(PlayerGame::from)
            .collect())
    }

    pub async fn search(&self, query: &str) -> Result<Vec<PlayerMatch>> {
        let con = self.db_pool.get().await?;

        let contains = format!("%{query}%");
        let starts = format!("{query}%");

        let stmt = con
            .prepare_cached(
                "SELECT player_uuid::text AS player_uuid, player_ign FROM (
                   SELECT DISTINCT ON (player_uuid) player_uuid, player_ign
                   FROM public.ign_history
                   WHERE player_ign ILIKE $1::text
                   ORDER BY player_uuid, id DESC
                 ) sub
                 ORDER BY
                   CASE WHEN player_ign ILIKE $2::text THEN 0 ELSE 1 END,
                   player_ign
                 LIMIT 10",
            )
            .await?;

        Ok(con
            .query(&stmt, &[&contains, &starts])
            .await?
            .iter()
            .map(PlayerMatch::from)
            .collect())
    }
}

/// The scraper uses uuidv7 ids, which carry their creation time.
fn created_at(id: Uuid) -> Option<DateTime<Utc>> {
    let (seconds, nanos) = id.get_timestamp()?.to_unix();
    DateTime::from_timestamp(seconds as i64, nanos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_uuids_from_names() {
        let uuid = "d8aa305e-264d-49b8-84ca-aaec79594666";
        assert_eq!(parse_uuid(uuid).as_deref(), Some(uuid));
        assert_eq!(parse_uuid(&uuid.replace('-', "")).as_deref(), Some(uuid));

        assert_eq!(parse_uuid("cruvex"), None);
        // Shaped like a uuid, but not hex.
        assert_eq!(parse_uuid("zzzzzzzz-zzzz-zzzz-zzzz-zzzzzzzzzzzz"), None);
        assert_eq!(parse_uuid(&"z".repeat(32)), None);
    }
}
