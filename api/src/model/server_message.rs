use serde::{Deserialize, Serialize};

/// A chat message CubeCraft sends on its own, which the mod can hide.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ServerMessage {
    #[serde(rename = "type")]
    pub kind: ServerMessageKind,
    /// A regex for the whole message, with every run of whitespace collapsed to one space.
    pub pattern: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerMessageKind {
    Announcement,
    Welcome,
}
