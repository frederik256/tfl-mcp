use std::time::Duration;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::{Client, Response, StatusCode, Url, header};
use serde_json::Value;

const PATH_COMPONENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~')
    .remove(b'!')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')')
    .remove(b'*');

#[derive(Clone)]
pub struct TflClient {
    base: Url,
    key: Option<String>,
    http: Client,
}

pub enum TflError {
    Ambiguous(Value),
    Request(String),
}

impl TflClient {
    pub fn new(base: Url, key: Option<String>) -> Result<Self, reqwest::Error> {
        let http = Client::builder()
            .user_agent("tfl-mcp/1.0")
            .timeout(Duration::from_secs(25))
            .referer(false)
            .build()?;
        Ok(Self { base, key, http })
    }

    pub async fn get(
        &self,
        path: &[String],
        query: &[(String, String)],
    ) -> Result<Value, TflError> {
        let mut url = self.base.clone();
        if path.iter().any(|s| matches!(s.as_str(), "." | "..")) {
            return Err(TflError::Request("Invalid TfL path segment".into()));
        }
        let encoded = path
            .iter()
            .map(|segment| utf8_percent_encode(segment, PATH_COMPONENT).to_string())
            .collect::<Vec<_>>()
            .join("/");
        url.set_path(&format!("/{encoded}"));
        if let Some(key) = &self.key {
            url.query_pairs_mut().append_pair("app_key", key);
        }
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }

        let response = self
            .http
            .get(url)
            .header(header::ACCEPT, "application/json")
            .send()
            .await
            .map_err(|e| TflError::Request(e.without_url().to_string()))?;
        let status = response.status();
        if status == StatusCode::MULTIPLE_CHOICES {
            return Err(TflError::Ambiguous(
                decode_json(response).await.unwrap_or_default(),
            ));
        }
        if !status.is_success() {
            let reason = status.canonical_reason().unwrap_or("");
            let mut body = response.text().await.unwrap_or_default();
            if let Some(key) = &self.key {
                body = body.replace(key, "[REDACTED]");
            }
            return Err(TflError::Request(format!(
                "TfL API error {}: {reason}. {body}",
                status.as_u16()
            )));
        }
        decode_json(response).await.map_err(TflError::Request)
    }
}

async fn decode_json(response: Response) -> Result<Value, String> {
    let bytes = response
        .bytes()
        .await
        .map_err(|e| e.without_url().to_string())?;
    let text = String::from_utf8_lossy(&bytes);
    serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(&text))
        .map_err(|e| format!("TfL JSON parse failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::TflServer;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::path};

    #[tokio::test]
    async fn a_slow_upstream_response_becomes_a_tool_error() {
        let upstream = MockServer::start().await;
        Mock::given(path("/AirQuality"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({}))
                    .set_delay(Duration::from_secs(5)),
            )
            .expect(1)
            .mount(&upstream)
            .await;
        let tfl = TflServer::new(TflClient {
            base: upstream.uri().parse().unwrap(),
            key: None,
            http: Client::builder()
                .timeout(Duration::from_millis(500))
                .build()
                .unwrap(),
        });
        let result = tfl.execute("air_quality", serde_json::Map::new()).await;
        assert_eq!(result.is_error, Some(true));
        assert_eq!(
            result.content[0].as_text().unwrap().text,
            "Error: TflError: error sending request"
        );
    }
}
