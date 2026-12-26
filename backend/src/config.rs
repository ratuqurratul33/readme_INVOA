pub struct Config {
    pub server_port: u16,
    pub database_url: Option<String>,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            server_port: std::env::var("SERVER_PORT")
                .ok().and_then(|value| value.parse().ok()).unwrap_or(8080),
            database_url: std::env::var("DATABASE_URL").ok(),
        }
    }
}

