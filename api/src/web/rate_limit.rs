use crate::app::error::{AppError, Result};
use axum::http::HeaderMap;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

// Set by Railway's edge to the visitor, also behind Cloudflare, replacing whatever the client sent.
const CLIENT_IP_HEADER: &str = "x-real-ip";

const WINDOW: Duration = Duration::from_secs(60);

/// Caps requests per client IP in each one-minute window. In memory, so counts are per API instance.
#[derive(Clone)]
pub struct RateLimiter {
    max: u32,
    window: Arc<Mutex<Window>>,
}

struct Window {
    started: Instant,
    counts: HashMap<IpAddr, u32>,
}

impl RateLimiter {
    pub fn per_minute(max: u32) -> Self {
        Self {
            max,
            window: Arc::new(Mutex::new(Window {
                started: Instant::now(),
                counts: HashMap::new(),
            })),
        }
    }

    /// Counts the request, or refuses it if its client is over the limit.
    pub fn check(&self, headers: &HeaderMap) -> Result<()> {
        // Public traffic always has the header; local and private network requests are not limited.
        let Some(ip) = client_ip(headers) else {
            return Ok(());
        };
        self.count(ip, Instant::now())
    }

    fn count(&self, ip: IpAddr, now: Instant) -> Result<()> {
        let mut window = self.window.lock().unwrap_or_else(PoisonError::into_inner);

        // One window for everyone, so clearing it also keeps the map from growing.
        if now.duration_since(window.started) >= WINDOW {
            window.started = now;
            window.counts.clear();
        }

        let count = window.counts.entry(ip).or_default();
        if *count >= self.max {
            let left = WINDOW.saturating_sub(now.duration_since(window.started));
            return Err(AppError::TooManyRequests {
                retry_after: left.as_secs() + 1,
            });
        }
        *count += 1;
        Ok(())
    }
}

fn client_ip(headers: &HeaderMap) -> Option<IpAddr> {
    let ip: IpAddr = headers
        .get(CLIENT_IP_HEADER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;

    Some(match ip.to_canonical() {
        // One connection usually owns a whole /64, so its addresses count as one client.
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from_bits(v6.to_bits() & !u128::from(u64::MAX))),
        v4 => v4,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(value: &str) -> IpAddr {
        client_ip(&headers(value)).unwrap()
    }

    fn headers(value: &str) -> HeaderMap {
        HeaderMap::from_iter([(CLIENT_IP_HEADER.parse().unwrap(), value.parse().unwrap())])
    }

    #[test]
    fn refuses_past_the_limit_until_the_next_window() {
        let limiter = RateLimiter::per_minute(2);
        let start = Instant::now();
        let a = ip("203.0.113.1");

        assert!(limiter.count(a, start).is_ok());
        assert!(limiter.count(a, start).is_ok());
        assert!(limiter.count(a, start).is_err());
        assert!(limiter.count(ip("203.0.113.2"), start).is_ok());
        assert!(limiter.count(a, start + WINDOW * 2).is_ok());
    }

    #[test]
    fn an_ipv6_64_is_one_client() {
        assert_eq!(ip("2001:db8:1:2::1"), ip("2001:db8:1:2:ffff::9"));
        assert_ne!(ip("2001:db8:1:2::1"), ip("2001:db8:1:3::1"));
        assert_eq!(ip("::ffff:203.0.113.1"), ip("203.0.113.1"));
    }

    #[test]
    fn requests_without_a_client_ip_are_not_limited() {
        let limiter = RateLimiter::per_minute(0);

        assert!(limiter.check(&HeaderMap::new()).is_ok());
        assert!(limiter.check(&headers("not an ip")).is_ok());
        assert!(limiter.check(&headers("203.0.113.1")).is_err());
    }
}
