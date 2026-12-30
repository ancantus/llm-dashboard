use std::{
    env, io,
    io::Write,
    net::{IpAddr, SocketAddr},
    path::PathBuf,
    time::Duration,
};

const DEFAULT_INTERFACE: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 3000;
const DEFAULT_LLAMA_HOST: &str = "0.0.0.0";
const DEFAULT_LLAMA_PORT: u16 = 11434;
const DEFAULT_METRICS_INTERVAL_SECS: u64 = 60;

pub struct AppConfig {
    interface: IpAddr,
    port: u16,
    llama_host: String,
    llama_port: u16,
    llama_cache_dir: String,
    metrics_interval_secs: u64,
    verbose: bool,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let interface =
            env_or("LLM_DASHBOARD_INTERFACE", DEFAULT_INTERFACE.to_string())?.parse()?;
        let port = env_or("LLM_DASHBOARD_PORT", DEFAULT_PORT.to_string())?.parse()?;
        let llama_host = env_or("LLM_DASHBOARD_LLAMA_HOST", DEFAULT_LLAMA_HOST.to_string())?;
        let llama_port =
            env_or("LLM_DASHBOARD_LLAMA_PORT", DEFAULT_LLAMA_PORT.to_string())?.parse()?;
        let llama_cache_dir = env_or("LLM_DASHBOARD_LLAMA_CACHE", String::new())?;
        let metrics_interval_secs = parse_metrics_interval(&env_or(
            "LLM_DASHBOARD_METRICS_INTERVAL",
            DEFAULT_METRICS_INTERVAL_SECS.to_string(),
        )?)?;
        let verbose = parse_bool_value(
            "LLM_DASHBOARD_VERBOSE",
            &env_or("LLM_DASHBOARD_VERBOSE", String::new())?,
        )?;

        Ok(Self {
            interface,
            port,
            llama_host,
            llama_port,
            llama_cache_dir,
            metrics_interval_secs,
            verbose,
        })
    }

    /// Applies command-line arguments on top of the environment-derived
    /// values, so CLI takes precedence over env over defaults. Returns
    /// `Ok(true)` when `--help` was handled and the program should exit.
    pub fn apply_cli_args(&mut self, args: &[String]) -> Result<bool, Box<dyn std::error::Error>> {
        let mut i = 0;
        while i < args.len() {
            let arg = &args[i];
            let (flag, inline_value) = match arg.split_once('=') {
                Some((name, value)) if name.starts_with("--") => {
                    (name.to_string(), Some(value.to_string()))
                }
                _ => (arg.clone(), None),
            };
            match flag.as_str() {
                "-h" | "--help" => {
                    print_usage();
                    return Ok(true);
                }
                "--interface" => {
                    let value = next_value(args, &mut i, &flag, inline_value)?;
                    self.interface = parse_ip(&flag, &value)?;
                }
                "--port" => {
                    let value = next_value(args, &mut i, &flag, inline_value)?;
                    self.port = parse_port(&flag, &value)?;
                }
                "--llama-host" => {
                    self.llama_host = next_value(args, &mut i, &flag, inline_value)?;
                }
                "--llama-port" => {
                    let value = next_value(args, &mut i, &flag, inline_value)?;
                    self.llama_port = parse_port(&flag, &value)?;
                }
                "--llama-cache" => {
                    self.llama_cache_dir = next_value(args, &mut i, &flag, inline_value)?;
                }
                "--metrics-interval" => {
                    let value = next_value(args, &mut i, &flag, inline_value)?;
                    self.metrics_interval_secs = parse_metrics_interval(&value)?;
                }
                "-v" | "--verbose" => {
                    self.verbose = match &inline_value {
                        Some(value) => parse_bool_value("--verbose", value)?,
                        None => true,
                    };
                }
                _ => return Err(format!("unknown argument: {arg}").into()),
            }
            i += 1;
        }
        Ok(false)
    }

    pub fn listen_address(&self) -> SocketAddr {
        SocketAddr::new(self.interface, self.port)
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

    pub fn metrics_interval(&self) -> Duration {
        Duration::from_secs(self.metrics_interval_secs)
    }

    /// Echo model stdout and stderr to the dashboard terminal too.
    /// Output always goes to the daily model log and the dashboard UI
    /// panel. This only controls the extra terminal copy.
    pub fn verbose(&self) -> bool {
        self.verbose
    }
}

fn parse_bool_value(label: &str, value: &str) -> Result<bool, Box<dyn std::error::Error>> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" | "" => Ok(false),
        _ => Err(
            format!("invalid boolean value for {label}: {value:?} (expected true or false)").into(),
        ),
    }
}

fn parse_metrics_interval(value: &str) -> Result<u64, Box<dyn std::error::Error>> {
    let secs: u64 = value.parse().map_err(|_| {
        format!("invalid metrics interval: {value:?} (expected a positive number of seconds)")
    })?;
    if secs == 0 {
        return Err("metrics interval must be at least 1 second".into());
    }
    Ok(secs)
}

fn next_value(
    args: &[String],
    i: &mut usize,
    flag: &str,
    inline_value: Option<String>,
) -> Result<String, Box<dyn std::error::Error>> {
    if let Some(value) = inline_value {
        if value.is_empty() {
            return Err(format!("missing value for {flag}").into());
        }
        return Ok(value);
    }
    *i += 1;
    match args.get(*i) {
        Some(value) if !value.starts_with("--") => Ok(value.clone()),
        _ => Err(format!("missing value for {flag}").into()),
    }
}

fn parse_ip(flag: &str, value: &str) -> Result<IpAddr, Box<dyn std::error::Error>> {
    value
        .parse::<IpAddr>()
        .map_err(|_| format!("invalid value for {flag}: {value:?} (expected an IP address)"))
        .map_err(Into::into)
}

fn parse_port(flag: &str, value: &str) -> Result<u16, Box<dyn std::error::Error>> {
    value
        .parse::<u16>()
        .map_err(|_| format!("invalid value for {flag}: {value:?} (expected a port number)"))
        .map_err(Into::into)
}

pub fn print_usage() {
    let _ = write_usage(&mut io::stdout().lock());
}

pub fn write_usage<W: Write>(out: &mut W) -> io::Result<()> {
    write!(
        out,
        "Usage: llm-dashboard [OPTIONS]\n\
         \n\
         Local LLM dashboard for managing llama-server runs.\n\
         \n\
         Options:\n\
         \x20     --interface <HOST>   Dashboard bind address (default: {DEFAULT_INTERFACE}) [env: LLM_DASHBOARD_INTERFACE]\n\
         \x20     --port <PORT>        Dashboard listen port (default: {DEFAULT_PORT}) [env: LLM_DASHBOARD_PORT]\n\
         \x20     --llama-host <HOST>  Host llama-server binds on (default: {DEFAULT_LLAMA_HOST}) [env: LLM_DASHBOARD_LLAMA_HOST]\n\
         \x20     --llama-port <PORT>  Port llama-server listens on (default: {DEFAULT_LLAMA_PORT}) [env: LLM_DASHBOARD_LLAMA_PORT]\n\
         \x20     --llama-cache <DIR>  Model cache directory passed to llama-server as LLAMA_CACHE (default: inherit) [env: LLM_DASHBOARD_LLAMA_CACHE]\n\
         \x20     --metrics-interval <SECS>  Scrape llama-server /metrics every SECS seconds while a preset runs (default: {DEFAULT_METRICS_INTERVAL_SECS}) [env: LLM_DASHBOARD_METRICS_INTERVAL]\n\
         \x20 -v, --verbose          Echo model stdout/stderr to the dashboard terminal too (default: false) [env: LLM_DASHBOARD_VERBOSE]\n\
         \x20 -h, --help               Print this help and exit\n\
         \n\
         Command-line values take precedence over environment variables.\n"
    )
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

#[cfg(test)]
mod tests;
