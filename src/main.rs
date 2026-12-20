mod server;
mod tfl;
mod tools;

use rmcp::{ServiceExt, transport::stdio};
use server::TflServer;
use tfl::TflClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let key = ["TFL_API_KEY", "TFL_APP_KEY"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty());
    if key.is_none() {
        eprintln!(
            "TFL_API_KEY is not set — requests will be rate-limited. Get a free key at https://api-portal.tfl.gov.uk/"
        );
    }
    let client = TflClient::new("https://api.tfl.gov.uk/".parse()?, key)?;
    TflServer::new(client)
        .serve(stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}
