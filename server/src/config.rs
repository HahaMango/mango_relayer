use std::{env, net::SocketAddr};

pub struct Config {
    pub addr: SocketAddr,
}

impl Config {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let addr = env::var("MANGO_RELAYER_ADDR")
            .unwrap_or_else(|_| "127.0.0.1:8080".to_owned())
            .parse()?;

        Ok(Self { addr })
    }
}
