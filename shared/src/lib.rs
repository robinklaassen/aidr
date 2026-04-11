use std::error::Error;
use std::time::Duration;

use reqwest::blocking::Client;
use reqwest::header;
use serde::Deserialize;
use simplelog::{ColorChoice, ConfigBuilder, LevelFilter, LevelPadding, TermLogger, TerminalMode};
use time::macros::format_description;

#[derive(Deserialize)]
pub struct AppConfig {
    pub ns_api_key: String,
    pub qdb_client_conf: String,
    pub enable_schedule: bool,
}

/// Configure the default logger for this application
/// Make log level configurable via env?
pub fn configure_logger() {
    TermLogger::init(
        LevelFilter::Info,
        ConfigBuilder::new()
            .set_time_format_custom(format_description!(
                "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z"
            ))
            .set_level_padding(LevelPadding::Right)
            .build(),
        TerminalMode::Stdout,
        ColorChoice::Auto,
    )
    .unwrap();
}

/// Create a configured HTTP client for calling the NS API
pub fn create_ns_api_client(api_key: &str) -> Result<Client, Box<dyn Error>> {
    let mut headers = header::HeaderMap::new();
    headers.insert(
        "Ocp-Apim-Subscription-Key",
        header::HeaderValue::from_str(api_key)?,
    );
    let http_client = Client::builder()
        .default_headers(headers)
        .connect_timeout(Duration::from_secs(1)) // establishing connection
        .timeout(Duration::from_secs(5)) // total request time
        .build()?;
    Ok(http_client)
}
