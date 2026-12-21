//! Client-side rate limiting that follows the trade site's `X-Rate-Limit-*` headers.
//!
//! Rules look like `5:10:60,15:60:300`: at most 5 requests in 10 s (else a 60 s
//! timeout), and so on. The state header (`1:10:0,...`) counts requests the server
//! has seen from this IP, which also includes the player's own browser on the trade
//! site, so it is merged into the local history.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub max: u32,
    pub period: Duration,
    pub penalty: Duration,
}

/// Parse `max:period:penalty,...`. Bad parts are skipped.
pub fn parse_rules(header: &str) -> Vec<Rule> {
    triples(header)
        .map(|(max, period, penalty)| Rule {
            max,
            period: Duration::from_secs(period.into()),
            penalty: Duration::from_secs(penalty.into()),
        })
        .collect()
}

fn triples(header: &str) -> impl Iterator<Item = (u32, u32, u32)> + '_ {
    header.split(',').filter_map(|part| {
        let mut it = part.trim().split(':').map(|n| n.parse::<u32>().ok());
        Some((it.next()??, it.next()??, it.next()??))
    })
}

#[derive(Debug, Clone)]
pub struct Policy {
    rules: Vec<Rule>,
    history: VecDeque<Instant>,
    blocked_until: Option<Instant>,
}

impl Policy {
    pub fn new(rules: Vec<Rule>) -> Self {
        Self {
            rules,
            history: VecDeque::new(),
            blocked_until: None,
        }
    }

    /// How long to wait before the next request is allowed.
    pub fn wait(&self, now: Instant) -> Duration {
        let mut wait = self
            .blocked_until
            .map(|t| t.saturating_duration_since(now))
            .unwrap_or_default();
        for rule in &self.rules {
            let max = rule.max as usize;
            if max == 0 || self.history.len() < max {
                continue;
            }
            // the request `max` places back must have left the window
            let t = self.history[self.history.len() - max];
            let free_at = t + rule.period;
            wait = wait.max(free_at.saturating_duration_since(now));
        }
        wait
    }

    pub fn record(&mut self, now: Instant) {
        self.history.push_back(now);
        self.prune(now);
    }

    /// Merge the server's view after a response.
    pub fn update(&mut self, rules: Option<&str>, state: Option<&str>, now: Instant) {
        if let Some(rules) = rules.map(parse_rules).filter(|r| !r.is_empty()) {
            self.rules = rules;
        }
        if let Some(state) = state {
            for (hits, period, restricted) in triples(state) {
                if restricted > 0 {
                    self.block_for(Duration::from_secs(restricted.into()), now);
                }
                let period = Duration::from_secs(period.into());
                let seen = self.count_since(now, period) as u32;
                // requests we did not make (e.g. the browser): count them as now
                for _ in seen..hits {
                    self.history.push_back(now);
                }
            }
        }
        self.prune(now);
    }

    /// A 429 response: wait as long as `Retry-After` says.
    pub fn block_for(&mut self, d: Duration, now: Instant) {
        let until = now + d;
        if self.blocked_until.is_none_or(|t| t < until) {
            self.blocked_until = Some(until);
        }
    }

    fn count_since(&self, now: Instant, period: Duration) -> usize {
        self.history
            .iter()
            .filter(|t| now.saturating_duration_since(**t) < period)
            .count()
    }

    fn prune(&mut self, now: Instant) {
        let longest = self
            .rules
            .iter()
            .map(|r| r.period)
            .max()
            .unwrap_or_default();
        while self
            .history
            .front()
            .is_some_and(|t| now.saturating_duration_since(*t) >= longest)
        {
            self.history.pop_front();
        }
        // keep the deque sorted even when synced entries were added
        self.history.make_contiguous().sort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[test]
    fn parses_rules() {
        assert_eq!(
            parse_rules("5:10:60,15:60:300, bad"),
            vec![
                Rule {
                    max: 5,
                    period: secs(10),
                    penalty: secs(60)
                },
                Rule {
                    max: 15,
                    period: secs(60),
                    penalty: secs(300)
                },
            ]
        );
    }

    #[test]
    fn waits_when_a_window_is_full() {
        let t0 = Instant::now();
        let mut p = Policy::new(parse_rules("3:10:60"));
        for i in 0..3 {
            assert_eq!(p.wait(t0 + secs(i)), Duration::ZERO);
            p.record(t0 + secs(i));
        }
        // the first request leaves the 10 s window at t0 + 10
        assert_eq!(p.wait(t0 + secs(3)), secs(7));
        assert_eq!(p.wait(t0 + secs(10)), Duration::ZERO);
    }

    #[test]
    fn longest_rule_wins() {
        let t0 = Instant::now();
        let mut p = Policy::new(parse_rules("2:1:0,3:60:0"));
        for i in 0..3 {
            p.record(t0 + secs(i * 2));
        }
        assert_eq!(p.wait(t0 + secs(5)), secs(55));
    }

    #[test]
    fn server_state_counts_requests_made_elsewhere() {
        let t0 = Instant::now();
        let mut p = Policy::new(parse_rules("5:10:60"));
        p.record(t0);
        // the server saw 5 requests in the window: 4 came from somewhere else
        p.update(None, Some("5:10:0"), t0);
        assert_eq!(p.wait(t0), secs(10));
    }

    #[test]
    fn restriction_and_retry_after_block() {
        let t0 = Instant::now();
        let mut p = Policy::new(parse_rules("5:10:60"));
        p.update(Some("5:10:60"), Some("6:10:60"), t0);
        assert_eq!(p.wait(t0), secs(60));
        p.block_for(secs(30), t0);
        assert_eq!(
            p.wait(t0),
            secs(60),
            "a shorter block never shortens a longer one"
        );
        assert_eq!(p.wait(t0 + secs(61)), Duration::ZERO);
    }

    #[test]
    fn new_rules_from_headers_replace_defaults() {
        let t0 = Instant::now();
        let mut p = Policy::new(parse_rules("100:10:0"));
        p.update(Some("1:10:0"), None, t0);
        p.record(t0);
        assert_eq!(p.wait(t0), secs(10));
    }
}
