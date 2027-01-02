//! GrandPhysics as tools for an AI agent, over the Model Context Protocol.
//!
//! The server speaks JSON lines on standard input and output. It answers both
//! the stateless revision of 2026-07-28 and the older ones that begin with
//! `initialize`. An agent can read, run and check. The one tool that writes,
//! `save_scene`, writes only a scene that passed every check.

mod roles;
mod tools;

pub use gp_know::Library;
pub use roles::get as role;
pub use tools::{Tools, list as tools};

use serde_json::{Value, json};
use std::io::{BufRead, Write};

/// The stateless revision, where every request names its version.
const MODERN: &str = "2026-07-28";
/// Revisions that open with `initialize`, newest first.
const LEGACY: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";

const INSTRUCTIONS: &str = "GrandPhysics simulates physics whose laws are proved in Lean. \
Numbers come from run_scene and sweep, statements from find_knowledge and read_declaration. \
Ask find_knowledge first. It takes plain words and returns passages to cite by id. \
Before you state a physical result, run it or cite a declaration. Say which of the two you did. \
A law marked \"proved\" is a theorem; the run only measures how well the floating-point code follows it.";

struct Failure {
    code: i64,
    message: String,
    data: Option<Value>,
}

fn invalid(message: impl Into<String>) -> Failure {
    Failure { code: -32602, message: message.into(), data: None }
}

/// Answers one message. Notifications and replies get no answer.
pub fn answer(tools: &Tools, message: &str) -> Option<Value> {
    let error = |id: Value, f: Failure| {
        let mut e = json!({"code": f.code, "message": f.message});
        if let Some(data) = f.data {
            e["data"] = data;
        }
        json!({"jsonrpc": "2.0", "id": id, "error": e})
    };
    let Ok(request) = serde_json::from_str::<Value>(message) else {
        return Some(error(Value::Null, Failure { code: -32700, message: "not JSON".into(), data: None }));
    };
    let id = request.get("id")?.clone();
    let method = request.get("method")?.as_str().unwrap_or("");
    Some(match handle(tools, method, &request["params"]) {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err(f) => error(id, f),
    })
}

fn handle(tools: &Tools, method: &str, params: &Value) -> Result<Value, Failure> {
    let version = params["_meta"][VERSION_KEY].as_str();
    if let Some(v) = version.filter(|v| *v != MODERN) {
        let data = json!({"supported": [MODERN], "requested": v});
        return Err(Failure { code: -32022, message: "Unsupported protocol version".into(), data: Some(data) });
    }
    let modern = version.is_some() || method == "server/discover";
    let info = json!({"name": "grandphysics", "title": "GrandPhysics", "version": env!("CARGO_PKG_VERSION")});
    let capabilities = json!({"tools": {}, "prompts": {}});
    let mut result = match method {
        "server/discover" => {
            json!({"supportedVersions": [MODERN], "capabilities": capabilities, "instructions": INSTRUCTIONS})
        }
        "initialize" if !modern => {
            let wanted = params["protocolVersion"].as_str().unwrap_or("");
            let agreed = LEGACY.iter().find(|v| **v == wanted).unwrap_or(&LEGACY[0]);
            json!({"protocolVersion": agreed, "capabilities": capabilities, "serverInfo": info, "instructions": INSTRUCTIONS})
        }
        "ping" if !modern => json!({}),
        "tools/list" => json!({"tools": tools::list()}),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("");
            let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match tools.call(name, arguments).ok_or_else(|| invalid(format!("no tool named {name:?}")))? {
                Ok(v) => {
                    let text = serde_json::to_string(&v).unwrap_or_default();
                    json!({"content": [{"type": "text", "text": text}], "structuredContent": v, "isError": false})
                }
                // The model reads this and can correct itself.
                Err(e) => json!({"content": [{"type": "text", "text": format!("{e:#}")}], "isError": true}),
            }
        }
        "prompts/list" => json!({"prompts": roles::list()}),
        "prompts/get" => {
            let name = params["name"].as_str().unwrap_or("");
            let text = roles::get(name, &params["arguments"]).map_err(invalid)?;
            json!({"messages": [{"role": "user", "content": {"type": "text", "text": text}}]})
        }
        _ => return Err(Failure { code: -32601, message: format!("no method {method:?}"), data: None }),
    };
    if modern {
        result["resultType"] = "complete".into();
        result["_meta"] = json!({"io.modelcontextprotocol/serverInfo": info});
        if method.ends_with("/list") || method == "server/discover" {
            result["ttlMs"] = 3_600_000.into();
            result["cacheScope"] = "public".into();
        }
    }
    Ok(result)
}

/// Serves until the input closes.
pub fn serve(tools: &Tools, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = answer(tools, &line) {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
    Ok(())
}
