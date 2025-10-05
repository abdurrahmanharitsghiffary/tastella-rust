use config::{Config, ConfigError, Environment};
use serde::de::DeserializeOwned;

pub fn init_environment_config<T>() -> Result<T, ConfigError>
where
    T: DeserializeOwned,
{
    let settings = Config::builder()
        .add_source(Environment::default())
        .build()?;
    settings.try_deserialize()
}
