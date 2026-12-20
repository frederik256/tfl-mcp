use std::process::Stdio;

use rmcp::{
    ServiceExt,
    model::CallToolRequestParams,
    transport::{TokioChildProcess, child_process::process_wrap::tokio::CommandWrap},
};
use tokio::io::{AsyncBufReadExt, BufReader};

#[tokio::test]
async fn stdio_client_can_initialize_list_and_call_without_an_api_key() {
    let process = CommandWrap::with_new(env!("CARGO_BIN_EXE_tfl-mcp"), |command| {
        command.env_remove("TFL_API_KEY").env_remove("TFL_APP_KEY");
    });
    let (transport, stderr) = TokioChildProcess::builder(process)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let client = ().serve(transport).await.unwrap();
    let stderr_line = BufReader::new(stderr.unwrap())
        .lines()
        .next_line()
        .await
        .unwrap()
        .unwrap();
    assert!(stderr_line.contains("TFL_API_KEY is not set"));

    let tools = client.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 42);
    assert!(tools.iter().any(|tool| tool.name == "journey_plan"
        && tool.input_schema["required"] == serde_json::json!(["from", "to"])));

    let result = client
        .call_tool(CallToolRequestParams::new("stoppoint_search"))
        .await
        .unwrap();
    assert_eq!(result.is_error, Some(true));
    assert!(result.content[0].as_text().unwrap().text.contains("query"));
    client.cancel().await.unwrap();
}
