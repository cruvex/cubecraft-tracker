use crate::service::{
    AuthService, GameService, MojangSessionClient, ObservationService, PlayerService, ScoreService,
    ServerService,
};
use crate::web::rate_limit::RateLimiter;
use axum::extract::FromRef;
use deadpool_postgres::Pool;

// The mod signs in about once a day; this leaves room for players sharing an IP.
const CHALLENGES_PER_MINUTE: u32 = 20;

#[derive(Clone, FromRef)]
pub struct AppState {
    pub auth: AuthService,
    pub challenge_limiter: RateLimiter,
    pub game: GameService,
    pub observation: ObservationService,
    pub player: PlayerService,
    pub score: ScoreService,
    pub server: ServerService,
}

impl AppState {
    pub fn initialize(db_pool: Pool, mojang: MojangSessionClient) -> Self {
        Self {
            auth: AuthService::new(db_pool.clone(), mojang),
            challenge_limiter: RateLimiter::per_minute(CHALLENGES_PER_MINUTE),
            game: GameService::new(db_pool.clone()),
            observation: ObservationService::new(db_pool.clone()),
            player: PlayerService::new(db_pool.clone()),
            score: ScoreService::new(db_pool.clone()),
            server: ServerService::new(db_pool),
        }
    }
}
