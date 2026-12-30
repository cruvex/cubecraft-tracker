use chrono::{DateTime, Duration, SubsecRound, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Most entries one request may carry; a lobby is well under this.
pub const MAX_BATCH: usize = 500;

const MAX_RANKS: usize = 16;
const MAX_RANK_LENGTH: usize = 32;
const MAX_GLOBAL_LEVEL: i64 = 100_000;
// Client clocks drift; anything further ahead than this is a broken clock, not an observation.
const MAX_CLOCK_SKEW: Duration = Duration::minutes(5);

/// One entry as the mod sends it. Unknown fields are ignored so the mod can add some first.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawObservation {
    pub uuid: String,
    pub name: String,
    pub ranks: Vec<String>,
    pub legacy: bool,
    pub global_level: i64,
    pub observed_at: String,
}

/// Everything about a player that, when it changes, starts a new history row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub ranks: Vec<String>,
    pub legacy: bool,
    pub global_level: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    /// Hyphenated lowercase, the form Postgres prints a uuid in.
    pub player: String,
    pub profile: Profile,
    pub observed_at: DateTime<Utc>,
}

impl RawObservation {
    /// The entry checked and normalised, or `None` if it should be skipped.
    pub fn validate(self, now: DateTime<Utc>) -> Option<Observation> {
        let player = Uuid::try_parse(self.uuid.trim())
            .ok()
            .filter(|id| !id.is_nil())?;

        if !is_minecraft_name(&self.name) {
            return None;
        }

        if self.ranks.len() > MAX_RANKS {
            return None;
        }
        let mut ranks = self
            .ranks
            .iter()
            .map(|rank| rank.trim().to_ascii_uppercase())
            .collect::<Vec<_>>();
        if !ranks.iter().all(|rank| is_rank_name(rank)) {
            return None;
        }
        // The mod may list ranks in any order; history should only move when the set does.
        ranks.sort();
        ranks.dedup();

        if !(0..=MAX_GLOBAL_LEVEL).contains(&self.global_level) {
            return None;
        }

        // Milliseconds, so the values survive a round trip through a JS Date.
        let observed_at = DateTime::parse_from_rfc3339(self.observed_at.trim())
            .ok()?
            .with_timezone(&Utc)
            .trunc_subsecs(3);
        if observed_at > now + MAX_CLOCK_SKEW {
            return None;
        }

        Some(Observation {
            player: player.hyphenated().to_string(),
            profile: Profile {
                name: self.name,
                ranks,
                legacy: self.legacy,
                global_level: self.global_level as i32,
            },
            observed_at,
        })
    }
}

fn is_minecraft_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn is_rank_name(rank: &str) -> bool {
    (1..=MAX_RANK_LENGTH).contains(&rank.len())
        && rank
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// What a batch did: `skipped` entries failed validation, `stale` ones were valid but older than
/// a different profile already recorded for that player.
#[derive(Serialize, Default, Debug, PartialEq, Eq)]
pub struct ObservationSummary {
    pub received: usize,
    pub skipped: usize,
    pub stale: usize,
    pub inserted: usize,
    pub updated: usize,
}
