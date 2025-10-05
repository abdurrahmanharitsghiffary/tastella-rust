pub use deadpool_redis::Connection;
pub use deadpool_redis::redis::AsyncCommands;
use deadpool_redis::{CreatePoolError, Pool, Runtime};

#[derive(Debug, Clone)]
pub struct Redis {
    pool: Pool,
}

impl Redis {
    pub fn new(
        hostname: &str,
        password: Option<&str>,
        max_size: usize,
    ) -> Result<Self, CreatePoolError> {
        let cfg = deadpool_redis::Config {
            connection: None,
            url: if let Some(pwd) = password {
                Some(format!("redis://:{}@{}", pwd, hostname))
            } else {
                Some(format!("redis://{}", hostname))
            },
            pool: Some(deadpool_redis::PoolConfig {
                max_size,
                ..Default::default()
            }),
        };

        let pool = cfg.create_pool(Some(Runtime::Tokio1))?;

        Ok(Self { pool })
    }

    pub async fn get_connection(
        &self
    ) -> Result<deadpool_redis::Connection, deadpool_redis::PoolError> {
        self.pool.get().await
    }
}
