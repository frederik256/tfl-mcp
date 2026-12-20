use std::{
    collections::BTreeSet,
    error::Error,
    process::Stdio,
    time::{SystemTime, UNIX_EPOCH},
};

use rmcp::{
    ServiceExt,
    model::{CallToolRequestParams, JsonObject},
    transport::{TokioChildProcess, child_process::process_wrap::tokio::CommandWrap},
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let program = std::env::args_os()
        .nth(1)
        .ok_or("usage: live_smoke <server-binary>")?;
    let (transport, _) = TokioChildProcess::builder(CommandWrap::with_new(program, |_| {}))
        .stderr(Stdio::inherit())
        .spawn()?;
    let client = ().serve(transport).await?;
    let tools = client.list_all_tools().await?;
    let cases: Vec<(String, JsonObject)> = include_str!("fixtures/live-calls.jsonl")
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    let advertised: BTreeSet<_> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    let exercised: BTreeSet<_> = cases.iter().map(|(name, _)| name.as_str()).collect();
    if advertised != exercised {
        return Err("live cases do not match the advertised tool catalog".into());
    }
    println!(
        "TfL MCP live stdio evidence | Unix timestamp {}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs()
    );
    println!("Advertised tools: {}", tools.len());

    let mut tool_errors = 0;
    let mut call_errors = 0;
    let total = cases.len();
    for (name, arguments) in cases {
        let args = serde_json::to_string(&arguments)?;
        let request = CallToolRequestParams::new(name.clone()).with_arguments(arguments);
        match client.call_tool(request).await {
            Ok(result) => {
                let label = if result.is_error == Some(true) {
                    tool_errors += 1;
                    "TOOL ERROR"
                } else {
                    "OK"
                };
                println!("\n=== {name} {args} | {label} ===");
                for content in result.content {
                    if let Some(t) = content.as_text() {
                        println!("{}", t.text);
                    } else {
                        println!("{}", serde_json::to_string(&content)?);
                    }
                }
            }
            Err(error) => {
                call_errors += 1;
                println!("\n=== {name} {args} | CALL FAILED ===\n{error}");
            }
        }
    }
    println!(
        "\nSummary: {} successful results, {tool_errors} tool errors, {call_errors} call errors",
        total - tool_errors - call_errors
    );
    client.cancel().await?;
    if call_errors > 0 {
        return Err("one or more MCP calls failed".into());
    }
    Ok(())
}
