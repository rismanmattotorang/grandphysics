//! The protocol as an editor speaks it.

use gp_agent::acp::{OpenScene, Server};
use gp_ai::{Chat, Kind, Problem};
use gp_local::{Cancel, ChatRequest, Delta, Message, Reply, Stop, ToolCall};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, PipeReader, PipeWriter, Write};
use std::path::PathBuf;
use std::time::Duration;

/// Echoes the question. `wait` goes on until it is stopped, and `save` asks for the tool.
struct Echo;

impl Chat for Echo {
    fn chat(&self, req: &ChatRequest, cancel: &Cancel, on: &mut dyn FnMut(Delta)) -> Result<Reply, Problem> {
        let last = req.messages.last().unwrap().text.clone();
        let mut message = Message::assistant(format!("You said: {last}"));
        let mut stop = Stop::Done;
        if last.ends_with("wait") {
            on(Delta::Text("One".into()));
            while !cancel.is_cancelled() {
                std::thread::sleep(Duration::from_millis(5));
            }
            stop = Stop::Cancelled;
        } else if last.ends_with("save") {
            message.text.clear();
            let args = json!({"file": "{}"});
            message.calls.push(ToolCall { id: "c1".into(), name: "save_scene".into(), args });
            stop = Stop::Tools;
        }
        on(Delta::Text(message.text.clone()));
        Ok(Reply { message, stop, usage: Default::default() })
    }
    fn name(&self) -> String {
        "Echo".into()
    }
}

struct Editor {
    to: PipeWriter,
    from: BufReader<PipeReader>,
    home: PathBuf,
    id: u64,
    updates: Vec<Value>,
    /// What the editor answers when it is asked for permission.
    allow: &'static str,
}

impl Editor {
    fn new(name: &str, works: bool) -> Self {
        let home = std::env::temp_dir().join(format!("gp-acp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        // The cloud mode keeps the test from looking for a model on this machine.
        std::fs::write(home.join("ai.json"), r#"{"mode": "cloud"}"#).unwrap();
        let mut e = Self::join(home, works);
        let r = e.call("initialize", json!({"protocolVersion": 1}));
        assert_eq!(r["result"]["protocolVersion"], 1);
        e
    }
    fn join(home: PathBuf, works: bool) -> Self {
        let (input, to) = std::io::pipe().unwrap();
        let (from, output) = std::io::pipe().unwrap();
        let connect = move |_: &gp_ai::Settings| -> Result<Box<dyn Chat>, Problem> {
            if works { Ok(Box::new(Echo)) } else { Err(Problem::new(Kind::NoKey, "There is no key for Claude.")) }
        };
        let server = Server::new(output, home.clone(), Box::new(connect));
        std::thread::spawn(move || server.serve(BufReader::new(input)).unwrap());
        Self { to, from: BufReader::new(from), home, id: 0, updates: vec![], allow: "no" }
    }
    fn send(&mut self, m: &Value) {
        writeln!(self.to, "{m}").unwrap();
    }
    fn start(&mut self, method: &str, params: Value) -> u64 {
        self.id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params}));
        self.id
    }
    /// Reads until the answer to `id`, and keeps the updates on the way.
    fn finish(&mut self, id: u64) -> Value {
        loop {
            let m = self.read();
            if m["method"] == "session/request_permission" {
                let reply = json!({"outcome": {"outcome": "selected", "optionId": self.allow}});
                self.send(&json!({"jsonrpc": "2.0", "id": m["id"], "result": reply}));
            } else if m["method"] == "session/update" {
                self.updates.push(m["params"]["update"].clone());
            } else if m["id"] == id {
                return m;
            }
        }
    }
    fn read(&mut self) -> Value {
        let mut line = String::new();
        assert!(self.from.read_line(&mut line).unwrap() > 0, "the agent ended");
        serde_json::from_str(&line).unwrap()
    }
    fn call(&mut self, method: &str, params: Value) -> Value {
        let id = self.start(method, params);
        self.finish(id)
    }
    fn open(&mut self) -> String {
        let cwd = self.home.to_string_lossy().into_owned();
        let r = self.call("session/new", json!({"cwd": cwd, "mcpServers": []}));
        r["result"]["sessionId"].as_str().unwrap().to_owned()
    }
    fn ask(&mut self, session: &str, text: &str) -> Value {
        self.updates.clear();
        self.call("session/prompt", json!({"sessionId": session, "prompt": [{"type": "text", "text": text}]}))
    }
    fn said(&self) -> String {
        let text = self.updates.iter().filter(|u| u["sessionUpdate"] == "agent_message_chunk");
        text.filter_map(|u| u["content"]["text"].as_str()).collect()
    }
}

#[test]
fn a_conversation_is_answered_kept_loaded_and_deleted() {
    let mut e = Editor::new("talk", true);
    let s = e.open();
    OpenScene::tell(&e.home, Some("plane-wave"));
    let r = e.ask(&s, "What is a wave?");
    // The look in the library is on screen from the first moment, and ends before the answer starts.
    let look: Vec<_> =
        e.updates.iter().filter(|u| u["toolCallId"].as_str().is_some_and(|i| i.starts_with("look-"))).collect();
    assert_eq!(
        (&look[0]["status"], &look.last().unwrap()["status"]),
        (&json!("in_progress"), &json!("completed")),
        "{look:?}"
    );
    assert_eq!(r["result"]["stopReason"], "end_turn");
    assert!(
        e.said().contains("Question: What is a wave?") && e.said().contains("The learner has this open"),
        "{}",
        e.said()
    );
    assert!(e.updates.iter().any(|u| u["sessionUpdate"] == "available_commands_update"));
    assert!(e.updates.iter().any(|u| u["title"] == "What is a wave?"));
    OpenScene::tell(&e.home, None);

    // After a restart.
    let mut e = Editor::join(e.home.clone(), true);
    let cwd = e.home.to_string_lossy().into_owned();
    let list = e.call("session/list", json!({"cwd": cwd}));
    assert_eq!(list["result"]["sessions"][0]["sessionId"], s.as_str());
    assert!(e.call("session/list", json!({"cwd": "/elsewhere"}))["result"]["sessions"].as_array().unwrap().is_empty());
    e.call("session/load", json!({"sessionId": s, "cwd": cwd, "mcpServers": []}));
    assert!(
        e.updates
            .iter()
            .any(|u| u["sessionUpdate"] == "user_message_chunk" && u["content"]["text"] == "What is a wave?")
    );
    assert!(e.said().contains("You said"));
    e.call("session/list", json!({"cwd": cwd}));
    let commands = e.updates.iter().any(|u| u["sessionUpdate"] == "available_commands_update");
    assert!(commands, "a loaded conversation has its commands");
    e.call("session/delete", json!({"sessionId": s}));
    assert!(
        e.call("session/load", json!({"sessionId": s, "cwd": cwd}))["error"]["message"]
            .as_str()
            .unwrap()
            .contains("gone")
    );
}

#[test]
fn a_stop_reaches_an_answer_that_is_being_written() {
    let mut e = Editor::new("stop", true);
    let s = e.open();
    let id = e.start("session/prompt", json!({"sessionId": s, "prompt": [{"type": "text", "text": "please wait"}]}));
    while e.said().is_empty() {
        let m = e.read();
        e.updates.push(m["params"]["update"].clone());
    }
    e.send(&json!({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": s}}));
    assert_eq!(e.finish(id)["result"]["stopReason"], "cancelled");
    assert_eq!(e.ask(&s, "And now?")["result"]["stopReason"], "end_turn");
}

#[test]
fn the_learner_decides_about_files() {
    let mut e = Editor::new("file", true);
    let s = e.open();
    let mut ids = vec![];
    for (allow, part) in [("no", "does not want"), ("yes", "Error")] {
        e.allow = allow;
        e.ask(&s, "please save");
        let mine = |u: &&Value| u["toolCallId"].as_str().is_some_and(|i| i.starts_with("c1-"));
        let results: Vec<_> = e.updates.iter().filter(mine).collect();
        assert!(json!(results).to_string().contains(part), "{results:?}");
        ids.push(results[0]["toolCallId"].clone());
    }
    assert_ne!(ids[0], ids[1], "the second step must not replace the first on screen");
}

#[test]
fn a_missing_key_is_explained_in_the_conversation() {
    let mut e = Editor::new("key", false);
    let s = e.open();
    assert_eq!(e.ask(&s, "Why?")["result"]["stopReason"], "end_turn");
    assert!(e.said().contains("no key for Claude") && e.said().contains("AI settings"), "{}", e.said());
    assert!(!e.home.join("chats").exists(), "nothing was answered, so nothing is kept");
}

#[test]
fn choices_in_the_panel_are_the_settings() {
    let mut e = Editor::new("choice", true);
    let s = e.open();
    let set = |id: &str, v: &str| json!({"sessionId": s, "configId": id, "value": v});
    let r = e.call("session/set_config_option", set("thinking", "deep"));
    assert_eq!(r["result"]["configOptions"][1]["currentValue"], "deep");
    let r = e.call("session/set_config_option", set("model", "cloud:claude-opus-5-6"));
    assert_eq!(r["result"]["configOptions"][0]["currentValue"], "cloud:claude-opus-5-6");
    let (saved, _) = gp_ai::Settings::load(&e.home.join("ai.json"));
    assert_eq!(saved.cloud.model(gp_ai::Provider::Claude), "claude-opus-5-6");
    assert!(e.call("session/set_config_option", set("model", "x:y"))["error"].is_object());
    // With memory and history off, nothing is written.
    std::fs::write(e.home.join("ai.json"), r#"{"mode":"cloud","privacy":{"keep_history":false,"remember":false}}"#)
        .unwrap();
    e.ask(&s, "What is a pendulum?");
    assert!(!e.home.join("chats").exists() && !e.home.join("learner.md").exists());
}
