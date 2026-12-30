use std::{env, io, net::SocketAddr, path::PathBuf};

const DEFAULT_PORT: u16 = 3000;
const DEFAULT_LLAMA_HOST: &str = "0.0.0.0";
const DEFAULT_LLAMA_PORT: u16 = 11434;

pub struct AppConfig {
    port: u16,
    llama_host: String,
    llama_port: u16,
    llama_cache_dir: String,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let port = env_or("LLM_DASHBOARD_PORT", DEFAULT_PORT.to_string())?.parse()?;
        let llama_host = env_or("LLM_DASHBOARD_LLAMA_HOST", DEFAULT_LLAMA_HOST.to_string())?;
        let llama_port =
            env_or("LLM_DASHBOARD_LLAMA_PORT", DEFAULT_LLAMA_PORT.to_string())?.parse()?;
        let llama_cache_dir = env_or("LLM_DASHBOARD_LLAMA_CACHE", String::new())?;

        Ok(Self {
            port,
            llama_host,
            llama_port,
            llama_cache_dir,
        })
    }

    pub fn listen_address(&self) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], self.port))
    }

    pub fn llama_host(&self) -> &str {
        &self.llama_host
    }

    pub fn llama_port(&self) -> u16 {
        self.llama_port
    }

    pub fn llama_cache_dir(&self) -> &str {
        &self.llama_cache_dir
    }
}

fn env_or(name: &str, default: String) -> Result<String, Box<dyn std::error::Error>> {
    match env::var(name) {
        Ok(value) => Ok(value),
        Err(env::VarError::NotPresent) => Ok(default),
        Err(error) => Err(Box::new(error)),
    }
}

pub fn executable_directory() -> io::Result<PathBuf> {
    let executable = env::current_exe()?;
    executable
        .parent()
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("executable path has no parent directory"))
}
