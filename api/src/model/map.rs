use serde::Serialize;
use tokio_postgres::Row;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameMap {
    pub game_id: i32,
    pub slug: String,
    pub name: String,
    pub active: bool,
    pub team_size: i32,
    pub max_teammate_distance: i32,
}

impl From<&Row> for GameMap {
    fn from(row: &Row) -> Self {
        Self {
            game_id: row.get("game_id"),
            slug: row.get("slug"),
            name: row.get("name"),
            active: row.get("active"),
            team_size: row.get("team_size"),
            max_teammate_distance: row.get("max_teammate_distance"),
        }
    }
}
