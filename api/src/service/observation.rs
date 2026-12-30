use crate::app::error::Result;
use crate::model::observation::{Observation, ObservationSummary, Profile};
use chrono::{DateTime, SecondsFormat, Utc};
use deadpool_postgres::Pool;
use serde_json::{Value, json};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Clone)]
pub struct ObservationService {
    db_pool: Pool,
}

impl ObservationService {
    pub fn new(db_pool: Pool) -> Self {
        Self { db_pool }
    }

    /// Records a batch of valid observations: a changed profile adds a row, an unchanged one
    /// only moves the latest row's `last_seen`. New rows keep `reporter`, the account that sent them.
    pub async fn record(
        &self,
        reporter: Uuid,
        observations: Vec<Observation>,
    ) -> Result<ObservationSummary> {
        if observations.is_empty() {
            return Ok(ObservationSummary::default());
        }

        let mut con = self.db_pool.get().await?;
        let tx = con.transaction().await?;

        // A stuck upload must not hold its pooled connection; the mod sends it again.
        tx.batch_execute("SET LOCAL statement_timeout = '3s'")
            .await?;

        let players: Vec<&str> = observations.iter().map(|o| o.player.as_str()).collect();

        // Keeps two batches from both inserting the same change; ordered, so they cannot deadlock.
        let lock = tx
            .prepare_cached(
                "SELECT pg_advisory_xact_lock(key) FROM (
                   SELECT hashtextextended(player, 0) AS key
                   FROM unnest($1::text[]) AS player
                   ORDER BY key
                 ) keys",
            )
            .await?;
        tx.query(&lock, &[&players]).await?;

        let latest = tx
            .prepare_cached(
                "SELECT DISTINCT ON (player)
                   player::text AS player, name, ranks, legacy, global_level, first_seen, last_seen
                 FROM player_observations
                 WHERE player = ANY($1::text[]::uuid[])
                 ORDER BY player, first_seen DESC",
            )
            .await?;
        let latest: HashMap<String, Period> = tx
            .query(&latest, &[&players])
            .await?
            .iter()
            .map(|row| {
                let period = Period {
                    player: row.get("player"),
                    profile: Profile {
                        name: row.get("name"),
                        ranks: row.get("ranks"),
                        legacy: row.get("legacy"),
                        global_level: row.get("global_level"),
                    },
                    first_seen: row.get("first_seen"),
                    last_seen: row.get("last_seen"),
                };
                (period.player.clone(), period)
            })
            .collect();

        let plan = plan(latest, observations);

        if !plan.inserts.is_empty() {
            let insert = tx
                .prepare_cached(
                    "INSERT INTO player_observations
                       (player, name, ranks, legacy, global_level, first_seen, last_seen, reported_by)
                     SELECT player, name, ranks, legacy, global_level, first_seen, last_seen, $2::uuid
                     FROM jsonb_to_recordset($1::text::jsonb) AS r(
                       player uuid, name text, ranks text[], legacy boolean, global_level integer,
                       first_seen timestamptz, last_seen timestamptz
                     )",
                )
                .await?;
            tx.execute(&insert, &[&to_json(&plan.inserts), &reporter])
                .await?;
        }

        if !plan.updates.is_empty() {
            let update = tx
                .prepare_cached(
                    "UPDATE player_observations o
                     SET last_seen = r.last_seen
                     FROM jsonb_to_recordset($1::text::jsonb) AS r(
                       player uuid, first_seen timestamptz, last_seen timestamptz
                     )
                     WHERE o.player = r.player AND o.first_seen = r.first_seen",
                )
                .await?;
            tx.execute(&update, &[&to_json(&plan.updates)]).await?;
        }

        tx.commit().await?;

        Ok(ObservationSummary {
            stale: plan.stale,
            inserted: plan.inserts.len(),
            updated: plan.updates.len(),
            ..Default::default()
        })
    }
}

/// One history row: a stretch in which a player's profile stayed the same.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Period {
    player: String,
    profile: Profile,
    first_seen: DateTime<Utc>,
    last_seen: DateTime<Utc>,
}

#[derive(Debug, Default)]
struct Plan {
    inserts: Vec<Period>,
    /// Existing latest rows whose `last_seen` moved.
    updates: Vec<Period>,
    stale: usize,
}

/// Folds the batch, oldest first per player, onto each player's latest stored row.
///
/// A different profile starts a new row only if it was seen after the current row was last
/// seen; one seen earlier is stale (a late batch, or another client with an older view) and
/// is dropped rather than written into the middle of the history.
fn plan(mut latest: HashMap<String, Period>, mut observations: Vec<Observation>) -> Plan {
    observations.sort_by(|a, b| {
        a.player
            .cmp(&b.player)
            .then(a.observed_at.cmp(&b.observed_at))
    });

    let mut plan = Plan::default();
    // The row each observation is compared against, and whether it is already stored / has moved.
    let mut current: Option<(Period, bool, bool)> = None;

    let finish = |plan: &mut Plan, current: Option<(Period, bool, bool)>| match current {
        Some((period, false, _)) => plan.inserts.push(period),
        Some((period, true, true)) => plan.updates.push(period),
        _ => {}
    };

    for observation in observations {
        if current
            .as_ref()
            .is_some_and(|(period, ..)| period.player != observation.player)
        {
            finish(&mut plan, current.take());
        }
        if current.is_none() {
            current = latest
                .remove(&observation.player)
                .map(|period| (period, true, false));
        }

        match &mut current {
            Some((period, _, moved)) if period.profile == observation.profile => {
                if observation.observed_at > period.last_seen {
                    period.last_seen = observation.observed_at;
                    *moved = true;
                }
            }
            Some((period, ..)) if observation.observed_at <= period.last_seen => {
                plan.stale += 1;
            }
            _ => {
                finish(&mut plan, current.take());
                current = Some((
                    Period {
                        player: observation.player,
                        profile: observation.profile,
                        first_seen: observation.observed_at,
                        last_seen: observation.observed_at,
                    },
                    false,
                    false,
                ));
            }
        }
    }
    finish(&mut plan, current);

    plan
}

fn to_json(periods: &[Period]) -> String {
    let timestamp = |t: &DateTime<Utc>| t.to_rfc3339_opts(SecondsFormat::AutoSi, true);

    Value::Array(
        periods
            .iter()
            .map(|p| {
                json!({
                    "player": p.player,
                    "name": p.profile.name,
                    "ranks": p.profile.ranks,
                    "legacy": p.profile.legacy,
                    "global_level": p.profile.global_level,
                    "first_seen": timestamp(&p.first_seen),
                    "last_seen": timestamp(&p.last_seen),
                })
            })
            .collect(),
    )
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::observation::RawObservation;
    use chrono::TimeZone;

    const ALICE: &str = "069a79f4-44e9-4726-a5be-fca90e38aaf5";
    const BOB: &str = "61699b2e-d327-4a01-9f1e-0ea8c3f06bc6";

    fn at(minute: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 10, 12, minute, 0).unwrap()
    }

    fn profile(global_level: i32) -> Profile {
        Profile {
            name: "Alice".into(),
            ranks: vec!["OBSIDIAN".into()],
            legacy: false,
            global_level,
        }
    }

    fn seen(player: &str, global_level: i32, minute: u32) -> Observation {
        Observation {
            player: player.into(),
            profile: profile(global_level),
            observed_at: at(minute),
        }
    }

    fn stored(player: &str, global_level: i32, first: u32, last: u32) -> Period {
        Period {
            player: player.into(),
            profile: profile(global_level),
            first_seen: at(first),
            last_seen: at(last),
        }
    }

    fn latest(rows: &[Period]) -> HashMap<String, Period> {
        rows.iter().map(|p| (p.player.clone(), p.clone())).collect()
    }

    #[test]
    fn a_new_player_gets_one_row_spanning_its_sightings() {
        let plan = plan(HashMap::new(), vec![seen(ALICE, 5, 3), seen(ALICE, 5, 1)]);

        assert_eq!(plan.inserts, vec![stored(ALICE, 5, 1, 3)]);
        assert!(plan.updates.is_empty());
    }

    #[test]
    fn a_repeat_batch_only_moves_last_seen() {
        let plan = plan(
            latest(&[stored(ALICE, 5, 1, 3), stored(BOB, 7, 1, 3)]),
            vec![seen(ALICE, 5, 9), seen(BOB, 7, 9)],
        );

        assert!(plan.inserts.is_empty());
        assert_eq!(
            plan.updates,
            vec![stored(ALICE, 5, 1, 9), stored(BOB, 7, 1, 9)]
        );
    }

    #[test]
    fn replaying_the_same_batch_changes_nothing() {
        let plan = plan(latest(&[stored(ALICE, 5, 1, 3)]), vec![seen(ALICE, 5, 3)]);

        assert!(plan.inserts.is_empty());
        assert!(plan.updates.is_empty());
        assert_eq!(plan.stale, 0);
    }

    #[test]
    fn a_changed_profile_adds_a_row_and_keeps_the_old_one() {
        let plan = plan(
            latest(&[stored(ALICE, 5, 1, 3)]),
            vec![seen(ALICE, 5, 4), seen(ALICE, 6, 5), seen(ALICE, 6, 8)],
        );

        assert_eq!(plan.updates, vec![stored(ALICE, 5, 1, 4)]);
        assert_eq!(plan.inserts, vec![stored(ALICE, 6, 5, 8)]);
    }

    #[test]
    fn changing_back_is_a_new_row_too() {
        let plan = plan(
            HashMap::new(),
            vec![seen(ALICE, 5, 1), seen(ALICE, 6, 2), seen(ALICE, 5, 3)],
        );

        assert_eq!(
            plan.inserts,
            vec![
                stored(ALICE, 5, 1, 1),
                stored(ALICE, 6, 2, 2),
                stored(ALICE, 5, 3, 3)
            ]
        );
    }

    #[test]
    fn a_different_profile_seen_before_the_latest_row_is_stale() {
        let plan = plan(latest(&[stored(ALICE, 6, 1, 5)]), vec![seen(ALICE, 5, 4)]);

        assert!(plan.inserts.is_empty());
        assert!(plan.updates.is_empty());
        assert_eq!(plan.stale, 1);
    }

    fn raw(uuid: &str) -> RawObservation {
        RawObservation {
            uuid: uuid.into(),
            name: "Alice".into(),
            ranks: vec!["obsidian".into(), "VIP".into(), "OBSIDIAN".into()],
            legacy: true,
            global_level: 42,
            observed_at: "2026-11-10T12:00:00.123456+01:00".into(),
        }
    }

    #[test]
    fn validation_normalises_an_entry() {
        let observation = raw("069A79F444E94726A5BEFCA90E38AAF5")
            .validate(at(0))
            .unwrap();

        assert_eq!(observation.player, ALICE);
        assert_eq!(observation.profile.ranks, vec!["OBSIDIAN", "VIP"]);
        assert_eq!(
            observation.observed_at,
            Utc.with_ymd_and_hms(2026, 11, 10, 11, 0, 0).unwrap()
                + chrono::Duration::milliseconds(123)
        );
    }

    #[test]
    fn validation_skips_bad_entries() {
        let now = at(0);
        let bad = |edit: fn(&mut RawObservation)| {
            let mut entry = raw(ALICE);
            edit(&mut entry);
            entry.validate(now).is_none()
        };

        assert!(bad(|e| e.uuid = "not-a-uuid".into()));
        assert!(bad(
            |e| e.uuid = "00000000-0000-0000-0000-000000000000".into()
        ));
        assert!(bad(|e| e.name = "".into()));
        assert!(bad(|e| e.name = "has space".into()));
        assert!(bad(|e| e.name = "a_name_that_is_too_long".into()));
        assert!(bad(|e| e.ranks = vec!["".into()]));
        assert!(bad(|e| e.ranks = vec!["OBSIDIAN;DROP".into()]));
        assert!(bad(|e| e.global_level = -1));
        assert!(bad(|e| e.observed_at = "yesterday".into()));
        assert!(bad(|e| e.observed_at = "2026-11-10T12:00:00".into()));
    }

    #[test]
    fn a_sighting_in_the_future_counts_as_now() {
        let mut entry = raw(ALICE);
        entry.observed_at = "2026-11-10T13:00:00Z".into();

        assert_eq!(entry.validate(at(0)).unwrap().observed_at, at(0));
    }
}
