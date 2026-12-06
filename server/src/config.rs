use std::env;

use anyhow::Context;
use reqwest::Url;

pub struct Config {
    pub llm_url: Url,
    pub llm_model: String,
    pub redis_url: String,
    pub database_url: String,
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
            redis_url: required("REDIS_URL")?,
            database_url: required("DATABASE_URL")?,
        })
    }
}

fn required(name: &str) -> anyhow::Result<String> {
    env::var(name).with_context(|| format!("{name} must be set"))
}
