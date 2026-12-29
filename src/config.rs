use std::{env, io, net::SocketAddr, path::PathBuf};

const DEFAULT_PORT: u16 = 3000;

pub struct AppConfig {
    port: u16,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let port = match env::var("LLM_DASHBOARD_PORT") {
            Ok(value) => value.parse()?,
            Err(env::VarError::NotPresent) => DEFAULT_PORT,
            Err(error) => return Err(Box::new(error)),
        };

        Ok(Self { port })
    }

    pub fn listen_address(&self) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], self.port))
    }
}

pub fn executable_directory() -> io::Result<PathBuf> {
    let executable = env::current_exe()?;
    executable
        .parent()
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("executable path has no parent directory"))
}
