use super::games::game_ids;
use deadpool_postgres::Pool;
use serde::Deserialize;
use std::collections::HashSet;
use std::error::Error;
use tracing::info;

const MAPS_JSON: &str = include_str!("../../data/maps.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MapDefinition {
    game_id: i32,
    // Never changed once given out, so clients can key on it.
    slug: String,
    name: String,
    // In the public rotation; every map can still come up in a private game.
    active: bool,
    team_size: i32,
    // Widest span between a team's cages, rounded up, plus 1; must stay below the gap to other teams.
    max_teammate_distance: i32,
}

fn parse_maps(json: &str, games: &HashSet<i32>) -> Result<Vec<MapDefinition>, Box<dyn Error>> {
    let maps: Vec<MapDefinition> = serde_json::from_str(json)?;

    let mut slugs = HashSet::new();
    let mut names = HashSet::new();

    for map in &maps {
        let key = format!("{}:{}", map.game_id, map.slug);
        let valid_slug = !map.slug.is_empty()
            && map
                .slug
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');

        if !games.contains(&map.game_id) {
            return Err(format!("maps.json has {key} for a game games.json does not have").into());
        }
        if !valid_slug || map.name.trim().is_empty() || map.team_size <= 0 || map.max_teammate_distance <= 0 {
            return Err(format!("maps.json has an invalid entry for {key}").into());
        }
        if !slugs.insert((map.game_id, &map.slug)) {
            return Err(format!("maps.json repeats {key}").into());
        }
        if !names.insert((map.game_id, map.name.to_lowercase())) {
            return Err(format!("maps.json repeats the name {} in game {}", map.name, map.game_id).into());
        }
    }

    Ok(maps)
}

/// Make the maps table match maps.json. Nothing refers to a map yet, so rows the file dropped are deleted.
pub async fn sync_maps(db_pool: &Pool) -> Result<(), Box<dyn Error>> {
    let maps = parse_maps(MAPS_JSON, &game_ids()?)?;
    let game_ids: Vec<i32> = maps.iter().map(|map| map.game_id).collect();
    let slugs: Vec<&str> = maps.iter().map(|map| map.slug.as_str()).collect();

    let mut con = db_pool.get().await?;
    let tx = con.transaction().await?;

    let upsert = tx
        .prepare(
            "INSERT INTO maps (game_id, slug, name, active, team_size, max_teammate_distance)
             VALUES ($1::int, $2::text, $3::text, $4::bool, $5::int, $6::int)
             ON CONFLICT (game_id, slug) DO UPDATE
               SET name                  = EXCLUDED.name,
                   active                = EXCLUDED.active,
                   team_size             = EXCLUDED.team_size,
                   max_teammate_distance = EXCLUDED.max_teammate_distance",
        )
        .await?;

    for map in &maps {
        tx.execute(
            &upsert,
            &[
                &map.game_id,
                &map.slug,
                &map.name,
                &map.active,
                &map.team_size,
                &map.max_teammate_distance,
            ],
        )
        .await?;
    }

    let removed = tx
        .execute(
            "DELETE FROM maps
             WHERE (game_id, slug) NOT IN (SELECT * FROM unnest($1::int[], $2::text[]))",
            &[&game_ids, &slugs],
        )
        .await?;

    tx.commit().await?;

    info!("Synced {} maps, removed {removed}", maps.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn games() -> HashSet<i32> {
        HashSet::from([1, 2])
    }

    fn entry(game_id: i32, slug: &str, name: &str) -> String {
        format!(
            r#"{{ "gameId": {game_id}, "slug": "{slug}", "name": "{name}", "active": true, "teamSize": 2, "maxTeammateDistance": 5 }}"#
        )
    }

    #[test]
    fn accepts_the_real_file() {
        assert!(!parse_maps(MAPS_JSON, &game_ids().unwrap()).unwrap().is_empty());
    }

    #[test]
    fn accepts_a_slug_in_two_games() {
        let json = format!("[{}, {}]", entry(1, "palace", "Palace"), entry(2, "palace", "Palace"));
        assert!(parse_maps(&json, &games()).is_ok());
    }

    #[test]
    fn rejects_no_distance() {
        let json = format!("[{}]", entry(1, "a", "A").replace(", \"maxTeammateDistance\": 5", ""));
        assert!(parse_maps(&json, &games()).is_err());
    }

    #[test]
    fn rejects_no_active() {
        let json = format!("[{}]", entry(1, "a", "A").replace("\"active\": true, ", ""));
        assert!(parse_maps(&json, &games()).is_err());
    }

    #[test]
    fn rejects_a_repeated_slug() {
        let json = format!("[{}, {}]", entry(1, "a", "A"), entry(1, "a", "B"));
        assert!(parse_maps(&json, &games()).is_err());
    }

    #[test]
    fn rejects_a_name_two_maps_share() {
        let json = format!("[{}, {}]", entry(1, "a", "A"), entry(1, "b", "a"));
        assert!(parse_maps(&json, &games()).is_err());
    }

    #[test]
    fn rejects_an_unknown_game() {
        let json = format!("[{}]", entry(3, "a", "A"));
        assert!(parse_maps(&json, &games()).is_err());
    }

    #[test]
    fn rejects_a_slug_with_spaces() {
        let json = format!("[{}]", entry(1, "cyber snow", "Cyber Snow"));
        assert!(parse_maps(&json, &games()).is_err());
    }

    #[test]
    fn rejects_a_zero_team_size() {
        let json = format!("[{}]", entry(1, "a", "A").replace("\"teamSize\": 2", "\"teamSize\": 0"));
        assert!(parse_maps(&json, &games()).is_err());
    }

    #[test]
    fn rejects_a_fractional_distance() {
        let json = format!("[{}]", entry(1, "a", "A").replace("\"maxTeammateDistance\": 5", "\"maxTeammateDistance\": 4.5"));
        assert!(parse_maps(&json, &games()).is_err());
    }

    #[test]
    fn rejects_a_blank_name() {
        let json = format!("[{}]", entry(1, "a", " "));
        assert!(parse_maps(&json, &games()).is_err());
    }

    #[test]
    fn rejects_an_unknown_field() {
        let json = format!("[{}]", entry(1, "a", "A").replace("\"slug\"", "\"slu\""));
        assert!(parse_maps(&json, &games()).is_err());
    }
}
