use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
        ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    },
    service::RequestContext,
};
use serde_json::{Map, Value, json};

use crate::{
    tfl::{TflClient, TflError},
    tools,
};

pub struct TflServer {
    client: TflClient,
    catalog: Vec<Tool>,
}

impl TflServer {
    pub fn new(client: TflClient) -> Self {
        let mut catalog: Vec<Tool> =
            serde_json::from_str(include_str!("tools.json")).expect("embedded TfL tool catalog");
        let accident = catalog
            .iter_mut()
            .find(|t| t.name == "accident_stats")
            .expect("accident_stats");
        let schema = std::sync::Arc::make_mut(&mut accident.input_schema);
        schema.get_mut("properties").expect("accident properties")["year"]["maximum"] =
            json!(jiff::Zoned::now().year() - 1);
        Self { client, catalog }
    }

    pub async fn execute(&self, name: &str, arguments: Map<String, Value>) -> CallToolResult {
        let Some(tool) = self.catalog.iter().find(|tool| tool.name == name) else {
            return error(format!("MCP error -32602: Tool {name} not found"));
        };
        let arguments = match validate(tool, arguments) {
            Ok(arguments) => arguments,
            Err(message) => return error(message),
        };
        let request = tools::route(name, &arguments);
        let text = match self.client.get(&request.path, &request.query).await {
            Ok(data) => tools::render(name, &arguments, &data),
            Err(TflError::Ambiguous(data)) if name == "journey_plan" => {
                tools::disambiguation(&data)
            }
            Err(TflError::Ambiguous(_)) => return error("Error: TflDisambiguationError".into()),
            Err(TflError::Request(message)) => return error(format!("Error: TflError: {message}")),
        };
        let mut result = CallToolResult::success(vec![ContentBlock::text(text)]);
        result.is_error = None;
        result
    }
}

impl ServerHandler for TflServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new("tfl-mcp-server", env!("CARGO_PKG_VERSION")),
        )
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(self.catalog.clone()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        Ok(self
            .execute(&request.name, request.arguments.unwrap_or_default())
            .await
            .into())
    }
}

fn error(message: String) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message)])
}

fn validate(tool: &Tool, incoming: Map<String, Value>) -> Result<Map<String, Value>, String> {
    let Some(properties) = tool
        .input_schema
        .get("properties")
        .and_then(Value::as_object)
    else {
        return Ok(Map::new());
    };
    let required = tool.input_schema.get("required").and_then(Value::as_array);
    let mut arguments = Map::new();
    let mut errors = Vec::new();
    for (key, field) in properties {
        let Some(mut value) = incoming.get(key).cloned() else {
            if required.is_some_and(|fields| fields.iter().any(|name| name == key)) {
                errors.push(format!("{key}: Required"));
            }
            continue;
        };
        if matches!(
            (tool.name.as_ref(), key.as_str()),
            ("accident_stats", "year") | ("line_status", "severity") | ("mode_arrivals", "count")
        ) {
            let number = match &value {
                Value::String(s) if s.trim().is_empty() => Some(0.0),
                Value::String(s) => s.trim().parse().ok(),
                Value::Bool(b) => Some(u8::from(*b).into()),
                Value::Null => Some(0.0),
                _ => value.as_f64(),
            };
            if let Some(n) = number.filter(|n| n.is_finite()) {
                value = if n.fract() == 0.0 && n >= i64::MIN as f64 && n < i64::MAX as f64 {
                    json!(n as i64)
                } else {
                    json!(n)
                };
            }
        }
        let kind = field["type"].as_str().unwrap_or("");
        let type_ok = match kind {
            "string" => value.is_string(),
            "number" => value.is_number(),
            "integer" => value.as_f64().is_some_and(|n| n.fract() == 0.0),
            "boolean" => value.is_boolean(),
            _ => false,
        };
        let issue = if !type_ok {
            Some(format!("expected {kind}"))
        } else if let Some(options) = field["enum"]
            .as_array()
            .filter(|opts| !opts.contains(&value))
        {
            Some(format!("expected one of {}", Value::Array(options.clone())))
        } else if let Some(s) = value.as_str() {
            let size = s.encode_utf16().count() as u64;
            if field["minLength"].as_u64().is_some_and(|min| size < min)
                || field["maxLength"].as_u64().is_some_and(|max| size > max)
            {
                Some("invalid string length".into())
            } else {
                None
            }
        } else if let Some(n) = value.as_f64() {
            let min = field["minimum"].as_f64();
            let max = field["maximum"].as_f64();
            let exclusive_min = field["exclusiveMinimum"]
                .as_f64()
                .or_else(|| (field["exclusiveMinimum"] == true).then_some(min).flatten());
            if min.is_some_and(|min| n < min)
                || max.is_some_and(|max| n > max)
                || exclusive_min.is_some_and(|min| n <= min)
            {
                Some("number outside allowed range".into())
            } else {
                None
            }
        } else {
            None
        };
        if let Some(issue) = issue {
            errors.push(format!("{key}: {issue}"));
        } else {
            arguments.insert(key.clone(), value);
        }
    }
    if errors.is_empty() {
        Ok(arguments)
    } else {
        Err(format!(
            "MCP error -32602: Input validation error: Invalid arguments for tool {tool}: {}",
            errors.join("; "),
            tool = tool.name
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use wiremock::{
        Mock, MockServer, Request, ResponseTemplate,
        matchers::{method, path},
    };

    fn text(result: &CallToolResult) -> &str {
        assert_eq!(result.content.len(), 1);
        &result.content[0].as_text().expect("text content").text
    }

    #[tokio::test]
    async fn tool_requests_and_success_text_match_the_typescript_server() {
        let upstream = MockServer::start().await;
        let tfl = TflServer::new(
            TflClient::new(upstream.uri().parse().unwrap(), Some("fixture-key".into())).unwrap(),
        );
        let mut covered = BTreeSet::new();
        for row in include_str!("../tests/fixtures/ts-parity.jsonl").lines() {
            let example: Value = serde_json::from_str(row).unwrap();
            let name = example["name"].as_str().unwrap();
            covered.insert(name.to_string());
            let expected_query: BTreeMap<String, String> =
                serde_json::from_value(example["query"].clone()).unwrap();
            let upstream_path = example["path"].as_str().unwrap();
            let mock = Mock::given(method("GET"))
                .and(path(upstream_path))
                .and(move |req: &Request| {
                    req.url
                        .query_pairs()
                        .into_owned()
                        .collect::<BTreeMap<_, _>>()
                        == expected_query
                })
                .respond_with(
                    ResponseTemplate::new(example["status"].as_u64().unwrap() as u16)
                        .set_body_json(&example["response"]),
                )
                .expect(1)
                .named(format!("{name}: {upstream_path}"));
            let _guard = mock.mount_as_scoped(&upstream).await;
            let result = tfl
                .execute(name, example["args"].as_object().unwrap().clone())
                .await;
            assert_ne!(result.is_error, Some(true), "{name}: {}", text(&result));
            assert_eq!(
                text(&result),
                example["expected"].as_str().unwrap(),
                "{name}: {}",
                example["args"]
            );
        }
        assert_eq!(
            covered,
            tfl.catalog
                .iter()
                .map(|tool| tool.name.to_string())
                .collect()
        );
        assert_eq!(covered.len(), 42);
    }

    #[tokio::test]
    async fn follows_tfl_stop_redirects_and_decodes_json_like_fetch() {
        let upstream = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/StopPoint/Sms/73241"))
            .respond_with(
                ResponseTemplate::new(302).insert_header("Location", "/StopPoint/490010260SD"),
            )
            .expect(1)
            .mount(&upstream)
            .await;
        Mock::given(method("GET"))
            .and(path("/StopPoint/490010260SD"))
            .respond_with(ResponseTemplate::new(200).set_body_raw(
                b"\xef\xbb\xbf{\"commonName\":\"Stop \xa9\",\"id\":\"490010260SD\"}".to_vec(),
                "application/json",
            ))
            .expect(1)
            .mount(&upstream)
            .await;
        let tfl = TflServer::new(TflClient::new(upstream.uri().parse().unwrap(), None).unwrap());
        let result = tfl
            .execute(
                "stoppoint_by_sms",
                json!({"id":"73241"}).as_object().unwrap().clone(),
            )
            .await;
        assert_ne!(result.is_error, Some(true), "{}", text(&result));
        assert!(text(&result).contains("Stop �"));
    }

    #[tokio::test]
    async fn upstream_errors_are_tool_errors_and_do_not_expose_the_api_key() {
        let upstream = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/Line/victoria/Status"))
            .respond_with(ResponseTemplate::new(429).set_body_string("limit hit for fixture-key"))
            .expect(1)
            .mount(&upstream)
            .await;
        Mock::given(method("GET"))
            .and(path("/AirQuality"))
            .respond_with(ResponseTemplate::new(200).set_body_string("<html>"))
            .expect(1)
            .mount(&upstream)
            .await;
        let tfl = TflServer::new(
            TflClient::new(upstream.uri().parse().unwrap(), Some("fixture-key".into())).unwrap(),
        );
        let result = tfl
            .execute(
                "line_status",
                json!({"ids":"victoria"}).as_object().unwrap().clone(),
            )
            .await;
        assert_eq!(result.is_error, Some(true));
        assert_eq!(
            text(&result),
            "Error: TflError: TfL API error 429: Too Many Requests. limit hit for [REDACTED]"
        );
        let result = tfl.execute("air_quality", Map::new()).await;
        assert_eq!(result.is_error, Some(true));
        assert!(text(&result).contains("TfL JSON parse failed"));
        assert!(!text(&result).contains("fixture-key"));
    }
}
