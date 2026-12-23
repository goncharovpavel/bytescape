//! AI/MCP is disabled in Read Only mode: no key is ever issued, no tool can
//! change anything, and the HTTP endpoint refuses every request.

#[path = "../../core/tests/common/mod.rs"]
mod common;

use std::{
    net::{Ipv4Addr, TcpListener},
    sync::Arc,
};

use bytescape_core::app::App;
use bytescape_mcp::{Tools, message, serve_http};
use common::Fixture;
use rmcp::{RoleClient, ServiceExt, model::CallToolRequestParams, service::RunningService};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

const FILES: &[(&str, usize)] = &[("big/movie.mov", 90_000), ("notes.txt", 5000)];

/// An agent connected to the tools, the way a real one is.
struct Agent(RunningService<RoleClient, ()>);

impl Agent {
    async fn of(app: Arc<App>) -> Self {
        let (ours, theirs) = tokio::io::duplex(1024 * 1024);
        tokio::spawn(async move { Tools::new(app).serve(ours).await.unwrap().waiting().await });
        Self(().serve(theirs).await.unwrap())
    }

    /// The answer, or why there is none.
    async fn call(&self, tool: &'static str, arguments: Value) -> Result<Value, String> {
        let arguments = arguments.as_object().unwrap().clone();
        let request = CallToolRequestParams::new(tool).with_arguments(arguments);
        let result = self.0.call_tool(request).await.map_err(|error| error.to_string())?;
        let text = result.content[0].as_text().unwrap().text.clone();
        if result.is_error == Some(true) { Err(text) } else { Ok(serde_json::from_str(&text).unwrap()) }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn tools_are_read_only_and_access_is_never_granted() {
    let fixture = Fixture::new(FILES);
    let test = fixture.start();
    test.scan_home();
    test.app.allow_agents();
    assert_eq!(test.app.agent_key(), None, "Read Only never issues an agent key");
    let agent = Agent::of(test.app.clone()).await;
    let tools = agent.0.list_all_tools().await.unwrap();
    let names: Vec<_> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(names.len(), 8);
    assert!(!names.contains(&"move_to_trash"));
    assert!(tools.iter().all(|tool| tool.description.is_some()));
    for name in [
        "list_scans",
        "get_scan",
        "list_folder",
        "search_scan",
        "largest_files",
        "file_types",
        "cleanup_suggestions",
        "duplicate_files",
    ] {
        assert!(names.contains(&name) && message("http://x", "key").contains(name), "{name}");
    }
    let refused = agent.call("list_scans", json!({})).await.unwrap_err();
    assert!(refused.contains("turned off"), "{refused}");
    assert!(agent.call("delete_everything", json!({})).await.is_err());
    let text = message("http://x", "key");
    assert!(!text.contains("move_to_trash") && !text.to_lowercase().contains("delete"));
    assert!(fixture.path("big/movie.mov").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn http_refuses_every_request_when_ai_is_disabled() {
    let fixture = Fixture::new(FILES);
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let test = fixture.start();
    test.scan_home();
    test.app.allow_agents();
    let app = test.app.clone();
    tokio::spawn(serve_http(listener, app));

    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "get_scan", "arguments": {} } });
    for auth in ["", "authorization: Bearer nope\r\n"] {
        let request = format!(
            "POST /mcp HTTP/1.1\r\nhost: {address}\r\n{auth}content-type: application/json\r\naccept: application/json, text/event-stream\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
            body.to_string().len()
        );
        assert_eq!(status(address, request).await, "401", "{auth}");
    }
}

async fn status(address: std::net::SocketAddr, request: String) -> String {
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut reply = [0; 4096];
    let length = stream.read(&mut reply).await.unwrap();
    String::from_utf8_lossy(&reply[..length]).split(' ').nth(1).unwrap_or("").to_owned()
}
