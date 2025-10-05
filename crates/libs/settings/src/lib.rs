mod config;
use config as tastella_config;
use serde::Deserialize;
use tracing::{debug, error, info};

#[derive(Debug, Deserialize, PartialEq, Eq, Clone)]
pub enum AppEnvironment {
    Development,
    Production,
    Staging,
}

impl Default for AppEnvironment {
    fn default() -> Self {
        Self::Development
    }
}

#[derive(Deserialize, Debug, Default, PartialEq, Eq, Clone)]
pub struct Settings {
    pub database_user: String,
    pub database_password: String,
    pub database_name: String,
    pub database_host: String,
    pub database_port: u64,
    #[serde(default = "default_max_conn")]
    pub database_max_conn: u32,
    #[serde(default = "default_min_conn")]
    pub database_min_conn: u32,
    pub redis_hostname: String,
    pub redis_password: Option<String>,
    #[serde(default = "defaul_redis_max_size")]
    pub redis_max_size: usize,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "Default::default")]
    pub app_env: AppEnvironment,
    #[serde(default = "Default::default")]
    pub enabled_metric_provider: bool,
}

fn default_max_conn() -> u32 {
    30
}

fn defaul_redis_max_size() -> usize {
    30
}

fn default_min_conn() -> u32 {
    10
}

fn default_port() -> u16 {
    8080
}

impl Settings {
    pub fn new() -> Self {
        match tastella_config::init_environment_config() {
            Ok(settings) => {
                info!("Config successfully deserialized.");
                settings
            }
            Err(err) => {
                error!(error = %err,  "Failed to deserialize config.");
                panic!("{}", err)
            }
        }
    }
}

use std::sync::LazyLock;

pub static SETTINGS: LazyLock<Settings> = LazyLock::new(|| {
    let settings = Settings::new();
    debug!(settings = ?settings);
    settings
});

#[cfg(test)]
mod tests {

    use super::Settings;
    use std::{
        env,
        path::{Path, PathBuf},
    };

    fn service_root() -> PathBuf {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        manifest_dir.to_path_buf()
    }

    #[test]
    fn test_settings_new_with_env_example() {
        dotenv::from_filename(service_root().join("./.env.example")).ok();

        // Call Settings::new to load the configuration.
        let settings = Settings::new();

        // Define the expected Settings instance.
        let expected = Settings {
            database_user: "UwU".to_string(),
            database_password: "Uwuw".to_string(),
            database_host: "localhost".to_string(),
            database_port: 5433,
            database_name: "UwU".to_string(),
            port: 9090,
            redis_hostname: "localhost".to_string(),
            redis_password: Some("redis".to_string()),
            database_max_conn: 30,
            database_min_conn: 10,
            redis_max_size: 30,
            enabled_metric_provider: false,
            ..Default::default()
        };

        // Assert that the loaded settings match the expected configuration.
        assert_eq!(settings, expected);

        // Clean Up
        unsafe { env::remove_var("CONFIG_PATH") };
    }
}
