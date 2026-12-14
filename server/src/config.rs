use std::env;

use anyhow::Context;
use axum::http::HeaderValue;
use reqwest::Url;

pub struct Config {
    pub llm_url: Url,
    pub llm_model: String,
    pub default_time_zone: String,
    pub redis_url: String,
    pub database_url: String,
    /// Origins other than the API's own that may call it, such as the desktop app.
    pub cors_allowed_origins: Vec<HeaderValue>,
}

impl Config {
    /// Reads the environment and the .env file.
    pub fn from_env() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();

        Ok(Self {
            llm_url: required("LLM_URL")?
                .parse()
                .context("LLM_URL is not a valid URL")?,
            llm_model: required("LLM_MODEL")?,
            default_time_zone: env::var("DEFAULT_TIME_ZONE")
                .unwrap_or_else(|_| "Europe/Warsaw".into()),
            redis_url: required("REDIS_URL")?,
            database_url: required("DATABASE_URL")?,
            cors_allowed_origins: origins("CORS_ALLOWED_ORIGINS")?,
        })
    }
}

fn required(name: &str) -> anyhow::Result<String> {
    env::var(name).with_context(|| format!("{name} must be set"))
}

/// Reads a comma separated list of origins. A missing variable means no origins.
fn origins(name: &str) -> anyhow::Result<Vec<HeaderValue>> {
    let Ok(value) = env::var(name) else {
        return Ok(Vec::new());
    };

    value
        .split(',')
        .map(str::trim)
        .filter(|origin| !origin.is_empty())
        .map(|origin| {
            HeaderValue::from_str(origin)
                .with_context(|| format!("{name} contains an invalid origin {origin}"))
        })
        .collect()
}
