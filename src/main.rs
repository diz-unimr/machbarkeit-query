mod auth;
mod client;
mod config;
mod model;
mod websocket;

use crate::auth::{TokenService, TokenServiceConfig};
use crate::client::TargetClient;
use crate::client::cql::CqlClient;
use crate::client::flare::FlareClient;
use crate::config::AppConfig;
use anyhow::anyhow;
pub use futures_util::StreamExt;
use log::error;
use reqwest::header::{AUTHORIZATION, HeaderValue};
use std::time::Duration;
use tokio::time::sleep;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), anyhow::Error> {
    // config
    let config = AppConfig::new().expect("Failed to load config");
    let filter = format!(
        "{}={level},tower_http={level}",
        env!("CARGO_CRATE_NAME"),
        level = config.app.log_level
    );
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| filter.into()))
        .init();

    // enable tls provider
    rustls::crypto::ring::default_provider()
        .install_default()
        .map_err(|_| anyhow!("Failed to install default rustls crypto provider"))?;

    // http client
    // let client = Client::builder().build()?;

    // auth token service
    let token_service = match &config.broker.auth.and_then(|a| a.client_credentials) {
        None => None,
        Some(auth) => {
            // token service
            let token_config = TokenServiceConfig {
                token_url: auth.clone().token_url,
                client_id: auth.client_id.clone(),
                client_secret: auth.client_secret.clone(),
            };

            // Create a new token service instance
            Some(TokenService::new(token_config))
        }
    };
    let mut request = config.broker.url.as_str().into_client_request()?;
    if let Some(service) = token_service {
        request.headers_mut().insert(
            AUTHORIZATION,
            HeaderValue::from_str(
                format!(
                    "Bearer {}",
                    service
                        .get_token()
                        .await
                        .map(|t| t.secret().to_string())
                        .map_err(|e| anyhow!("Failed to open file: {}", e))?
                )
                .as_str(),
            )?,
        );
    };

    let client: TargetClient = match config.feasibility.service.to_lowercase().as_str() {
        "cql" => Ok(TargetClient::Cql(CqlClient::new(
            &config.feasibility,
            &config.fhir_server.ok_or(anyhow!(
                "FHIR server config missing for feasibility target: CQL"
            ))?,
        )?)),
        "flare" => Ok(TargetClient::Flare(FlareClient::new(&config.feasibility)?)),
        v => Err(anyhow::anyhow!("Unknown query service: {v}")),
    }?;

    loop {
        // connect to websocket
        let _ = websocket::connect(&request, client.clone()).await;
        error!("Websocket connection failed. Retrying in 10 seconds...");
        sleep(Duration::from_secs(10)).await;
    }
}
