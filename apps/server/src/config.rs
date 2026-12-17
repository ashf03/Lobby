use std::env;
use std::net::SocketAddr;

#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub log_level: String,
    pub max_sessions: usize,
    pub max_peers_per_session: usize,
    pub session_idle_secs: u64,
    pub session_max_age_secs: u64,
    pub reconnect_grace_secs: u64,
    pub heartbeat_interval_ms: u64,
    pub heartbeat_timeout_ms: u64,
    /// Max envelopes per connection per second (simple token bucket).
    pub rate_limit_per_sec: u32,
    /// `local` = server spawns PTY; `relay` = forward only (host bridge).
    pub pty_mode: String,
    pub pty_cwd: Option<String>,
    pub max_terminals_per_session: usize,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            host: env::var("LOBBY_HOST").unwrap_or_else(|_| "127.0.0.1".into()),
            port: env_u16("LOBBY_PORT", 7420),
            log_level: env::var("LOBBY_LOG_LEVEL").unwrap_or_else(|_| "info".into()),
            max_sessions: env_usize("LOBBY_MAX_SESSIONS", 100),
            max_peers_per_session: env_usize("LOBBY_MAX_PEERS_PER_SESSION", 16),
            session_idle_secs: env_u64("LOBBY_SESSION_IDLE_SECS", 3600),
            session_max_age_secs: env_u64("LOBBY_SESSION_MAX_AGE_SECS", 0),
            reconnect_grace_secs: env_u64("LOBBY_RECONNECT_GRACE_SECS", 120),
            heartbeat_interval_ms: env_u64("LOBBY_HEARTBEAT_INTERVAL_MS", 15_000),
            heartbeat_timeout_ms: env_u64("LOBBY_HEARTBEAT_TIMEOUT_MS", 10_000),
            rate_limit_per_sec: env_u32("LOBBY_RATE_LIMIT_PER_SEC", 100),
            pty_mode: env::var("LOBBY_PTY_MODE").unwrap_or_else(|_| "local".into()),
            pty_cwd: env::var("LOBBY_PTY_CWD").ok().filter(|s| !s.is_empty()),
            max_terminals_per_session: env_usize("LOBBY_MAX_TERMINALS_PER_SESSION", 8),
        }
    }

    pub fn pty_local(&self) -> bool {
        self.pty_mode.eq_ignore_ascii_case("local")
    }

    pub fn bind_addr(&self) -> SocketAddr {
        format!("{}:{}", self.host, self.port)
            .parse()
            .expect("invalid LOBBY_HOST/LOBBY_PORT")
    }
}

fn env_u16(key: &str, default: u16) -> u16 {
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn env_u32(key: &str, default: u32) -> u32 {
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn env_u64(key: &str, default: u64) -> u64 {
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn env_usize(key: &str, default: usize) -> usize {
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}
