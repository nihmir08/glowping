//! The few requests Glowping sends to services in the internet, each of them only after the user asked for it.

use std::{sync::OnceLock, time::Duration};

use serde_json::Value;

const PATIENCE: Duration = Duration::from_secs(15);

/// The service could not be reached at all.
#[derive(Debug)]
pub struct Offline;

/// Created with the first request: most of the time nobody needs it.
fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        let builder = reqwest::Client::builder()
            .user_agent(concat!("Glowping/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(PATIENCE / 3)
            .timeout(PATIENCE);
        builder.build().unwrap_or_default()
    })
}

/// Status and answer; `Null` if the answer is not JSON.
async fn send(request: reqwest::RequestBuilder) -> Result<(u16, Value), Offline> {
    let answer = request.send().await.map_err(|_| Offline)?;
    let status = answer.status().as_u16();
    Ok((status, answer.json().await.unwrap_or_default()))
}

pub async fn post(url: &str, body: &Value) -> Result<(u16, Value), Offline> {
    send(client().post(url).json(body)).await
}

/// For large files: no limit for the whole transfer, only for a standstill.
pub async fn stream(url: &str) -> Result<reqwest::Response, Offline> {
    let builder = reqwest::Client::builder()
        .user_agent(concat!("Glowping/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(PATIENCE)
        .read_timeout(PATIENCE);
    builder.build().map_err(|_| Offline)?.get(url).send().await.map_err(|_| Offline)
}

pub async fn get(url: &str) -> Result<(u16, Value), Offline> {
    send(client().get(url)).await
}
