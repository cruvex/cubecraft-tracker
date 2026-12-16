use serde::{Deserialize, Serialize};

/// A chest that is always in the main lobby, so never the hidden one.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecorativeChest {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}
