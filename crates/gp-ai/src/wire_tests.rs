//! Every provider against a small server that speaks its format. No real key is used and nothing is billed.

use crate::chat::{Chat, connect_cloud, server_models, stand_in, test_key_at};
use crate::cloud::Provider;
use crate::keys::Secret;
use crate::problem::Kind;
use crate::settings::{Engine, Mode, Settings};
use gp_local::{Cancel, ChatRequest, Delta, Message, Stop, ToolSpec};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const KEY: &str = "sk-test-not-a-real-key";

struct Seen {
    line: String,
    head: String,
    body: Value,
}

/// Answers one request after another, each with a status and a body.
fn serve(answers: Vec<(u16, String)>) -> (String, Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (out, seen) = channel();
    std::thread::spawn(move || {
        for (status, body) in answers {
            let (mut s, _) = listener.accept().unwrap();
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut line, mut head) = (String::new(), String::new());
            r.read_line(&mut line).unwrap();
            let mut length = 0;
            loop {
                let mut h = String::new();
                r.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                let h = h.to_lowercase();
                if let Some(n) = h.strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                head += &h;
            }
            let mut b = vec![0; length];
            r.read_exact(&mut b).unwrap();
            let _ = out.send(Seen { line, head, body: serde_json::from_slice(&b).unwrap_or_default() });
            let kind = if body.starts_with(['{', '[']) { "application/json" } else { "text/event-stream" };
            let _ = write!(s, "HTTP/1.1 {status} X\r\ncontent-type: {kind}\r\nconnection: close\r\n\r\n{body}");
        }
    });
    (url, seen)
}

/// Server-sent events, with names where the format has them.
fn events(list: &[Value]) -> String {
    list.iter().map(|v| format!("event: {}\ndata: {v}\n\n", v["type"].as_str().unwrap_or("message"))).collect()
}

/// An answer that thinks, says "Let me check.", and runs a scene.
fn tool_answer(p: Provider) -> String {
    match p {
        Provider::Claude => {
            let start =
                |i: u8, block: Value| json!({"type": "content_block_start", "index": i, "content_block": block});
            let delta = |i: u8, d: Value| json!({"type": "content_block_delta", "index": i, "delta": d});
            let stop = |i: u8| json!({"type": "content_block_stop", "index": i});
            events(&[
                json!({"type": "message_start", "message": {"id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-6",
                    "content": [], "stop_reason": null, "stop_sequence": null, "usage": {"input_tokens": 10, "output_tokens": 1, "cache_read_input_tokens": 90}}}),
                start(0, json!({"type": "thinking", "thinking": "", "signature": ""})),
                delta(0, json!({"type": "thinking_delta", "thinking": "A scene knows."})),
                delta(0, json!({"type": "signature_delta", "signature": "c2ln"})),
                stop(0),
                start(1, json!({"type": "text", "text": ""})),
                delta(1, json!({"type": "text_delta", "text": "Let me "})),
                delta(1, json!({"type": "text_delta", "text": "check."})),
                stop(1),
                start(2, json!({"type": "tool_use", "id": "toolu_1", "name": "run_scene", "input": {}})),
                delta(2, json!({"type": "input_json_delta", "partial_json": "{\"scene\": \"orb"})),
                delta(2, json!({"type": "input_json_delta", "partial_json": "it\"}"})),
                stop(2),
                json!({"type": "message_delta", "delta": {"stop_reason": "tool_use", "stop_sequence": null}, "usage": {"output_tokens": 30}}),
                json!({"type": "message_stop"}),
            ])
        }
        Provider::OpenAi => events(&[
            json!({"type": "response.created", "response": {}}),
            json!({"type": "response.reasoning_summary_text.delta", "delta": "A scene knows."}),
            json!({"type": "response.output_text.delta", "delta": "Let me "}),
            json!({"type": "response.output_text.delta", "delta": "check."}),
            json!({"type": "response.completed", "response": {"status": "completed", "incomplete_details": null, "output": [
                {"type": "reasoning", "id": "rs_1", "summary": [], "encrypted_content": "c2ln"},
                {"type": "message", "id": "msg_1", "role": "assistant", "status": "completed", "content": [{"type": "output_text", "text": "Let me check.", "annotations": []}]},
                {"type": "function_call", "id": "fc_1", "call_id": "call_1", "name": "run_scene", "arguments": "{\"scene\": \"orbit\"}", "status": "completed"}],
                "usage": {"input_tokens": 100, "input_tokens_details": {"cached_tokens": 90}, "output_tokens": 30}}}),
        ]),
        _ => {
            let delta = |d: Value| json!({"choices": [{"delta": d, "finish_reason": null}]});
            let thought = if p == Provider::DeepSeek {
                vec![delta(json!({"reasoning_content": "A scene "})), delta(json!({"reasoning_content": "knows."}))]
            } else {
                vec![
                    delta(
                        json!({"reasoning": "A scene ", "reasoning_details": [{"type": "reasoning.text", "index": 0, "text": "A scene "}]}),
                    ),
                    delta(
                        json!({"reasoning": "knows.", "reasoning_details": [{"type": "reasoning.text", "index": 0, "text": "knows.", "signature": "c2ln"}]}),
                    ),
                ]
            };
            let rest = [
                delta(json!({"content": "Let me "})),
                delta(json!({"content": "check."})),
                delta(
                    json!({"tool_calls": [{"index": 0, "id": "call_1", "type": "function", "function": {"name": "run_scene", "arguments": "{\"scene\": "}}]}),
                ),
                delta(json!({"tool_calls": [{"index": 0, "function": {"arguments": "\"orbit\"}"}}]})),
                json!({"choices": [{"delta": {}, "finish_reason": "tool_calls"}]}),
                json!({"choices": [], "usage": {"prompt_tokens": 100, "completion_tokens": 30, "prompt_tokens_details": {"cached_tokens": 90}}}),
            ];
            events(&[thought, rest.to_vec()].concat()) + ": keep alive\n\ndata: [DONE]\n\n"
        }
    }
}

fn key() -> Secret {
    Secret::new(KEY).unwrap()
}

fn open(p: Provider, url: &str) -> Box<dyn Chat> {
    connect_cloud(p, &p.info().models[0].id, Some(key()), url).unwrap()
}

fn request() -> ChatRequest {
    ChatRequest {
        messages: vec![Message::system("Be brief."), Message::user("How long is a year?")],
        tools: vec![ToolSpec {
            name: "run_scene".into(),
            description: "Runs a scene.".into(),
            parameters: json!({"type": "object", "properties": {"scene": {"type": "string"}}, "required": ["scene"]}),
        }],
        max_tokens: 500,
        ..Default::default()
    }
}

#[test]
fn every_provider_streams_thinks_and_uses_tools() {
    for p in Provider::ALL {
        let (url, seen) = serve(vec![(200, tool_answer(p)), (200, tool_answer(p))]);
        let chat = open(p, &url);
        let mut req = request();
        let (mut text, mut reasoning) = (String::new(), String::new());
        let r = chat
            .chat(&req, &Cancel::default(), &mut |d| match d {
                Delta::Text(t) => text += &t,
                Delta::Reasoning(t) => reasoning += &t,
                Delta::Reading(..) => {}
            })
            .unwrap();
        assert_eq!((text.as_str(), reasoning.as_str()), ("Let me check.", "A scene knows."), "{p:?}");
        assert_eq!((r.message.text.as_str(), r.stop), ("Let me check.", Stop::Tools), "{p:?}");
        assert_eq!(
            (r.message.calls[0].name.as_str(), &r.message.calls[0].args),
            ("run_scene", &json!({"scene": "orbit"}))
        );
        assert_eq!((r.usage.input, r.usage.cached, r.usage.output), (100, 90, 30), "{p:?}");

        let first = seen.recv().unwrap();
        assert!(first.head.contains(KEY) && !first.body.to_string().contains(KEY));
        assert_eq!(first.body["model"], p.info().models[0].id);
        assert!(first.body["tools"].to_string().contains("run_scene"));

        // The next request carries the answer as the provider wrote it, signature included, and the result.
        let call = r.message.calls[0].clone();
        req.messages.push(r.message);
        req.messages.push(Message::tool(&call, "365.25 days"));
        chat.chat(&req, &Cancel::default(), &mut |_| {}).unwrap();
        let second = seen.recv().unwrap().body;
        let sent = second.to_string();
        assert!(sent.contains("365.25 days") && sent.contains(&call.id), "{p:?}: {sent}");
        let kept = if p == Provider::DeepSeek { r#""reasoning_content":"A scene knows.""# } else { "c2ln" };
        assert!(sent.contains(kept), "{p:?}: {sent}");
        // The beginning did not change, so the provider can reuse what it has read.
        let list = |v: &Value| v["messages"].as_array().or(v["input"].as_array()).unwrap().clone();
        assert!(list(&second).starts_with(&list(&first.body)), "{p:?}");

        // Another model gets the same conversation without the private parts.
        let other = Provider::ALL[(p as usize + 1) % 4];
        let (url, seen) = serve(vec![(200, tool_answer(other))]);
        open(other, &url).chat(&req, &Cancel::default(), &mut |_| {}).unwrap();
        let sent = seen.recv().unwrap().body.to_string();
        assert!(sent.contains("365.25 days") && sent.contains(&call.id) && !sent.contains("c2ln"), "{other:?}: {sent}");
    }
}

#[test]
fn errors_say_what_to_do_and_never_show_the_key() {
    for p in Provider::ALL {
        let error = |text: &str| json!({"type": "error", "error": {"type": "x", "message": text}}).to_string();
        let (url, _seen) = serve(vec![(401, error(&format!("Incorrect API key provided: {KEY}")))]);
        let e = open(p, &url).chat(&request(), &Cancel::default(), &mut |_| {}).unwrap_err();
        assert_eq!(e.kind, Kind::BadKey, "{p:?}: {e}");
        assert!(!e.to_string().contains(KEY) && e.to_string().contains("AI settings"), "{e}");

        // A busy provider is asked again.
        let (url, _seen) = serve(vec![(429, error("Slow down")), (200, tool_answer(p))]);
        assert!(open(p, &url).chat(&request(), &Cancel::default(), &mut |_| {}).is_ok(), "{p:?}");

        // An answer that breaks off is an error, not a short answer.
        let whole = tool_answer(p);
        let half = whole.split("check.").next().unwrap().rsplit_once("event:").unwrap().0.to_owned();
        let (url, _seen) = serve(vec![(200, half)]);
        let e = open(p, &url).chat(&request(), &Cancel::default(), &mut |_| {}).unwrap_err();
        assert_eq!(e.kind, Kind::Offline, "{p:?}: {e}");
    }
}

#[test]
fn an_unreachable_provider_is_offline() {
    for p in [Provider::OpenAi, Provider::DeepSeek] {
        let e = open(p, "http://127.0.0.1:9").chat(&request(), &Cancel::default(), &mut |_| {}).unwrap_err();
        assert!(e.kind == Kind::Offline && e.to_string().contains("local AI"), "{e}");
    }
}

#[test]
fn cancelling_does_not_wait_for_the_network() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let chat = open(Provider::DeepSeek, &format!("http://{}", listener.local_addr().unwrap()));
    let cancel = Cancel::default();
    let c = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        c.cancel();
    });
    let began = Instant::now();
    assert_eq!(chat.chat(&request(), &cancel, &mut |_| {}).unwrap().stop, Stop::Cancelled);
    assert!(began.elapsed() < Duration::from_secs(1));
}

#[test]
fn a_key_is_tested_without_a_question() {
    for p in Provider::ALL {
        let model = &p.info().models[0].id;
        let good = match p {
            Provider::Claude => {
                vec![json!({"type": "model", "id": model, "display_name": "x", "created_at": "2026-12-01T00:00:00Z"})]
            }
            Provider::OpenRouter => vec![json!({"data": {"label": "x"}}), json!({"data": [{"id": model}]})],
            _ => vec![json!({"data": [{"id": model}]})],
        };
        let (url, seen) = serve(good.iter().map(|v| (200, v.to_string())).collect());
        test_key_at(p, &key(), model, &url).unwrap_or_else(|e| panic!("{p:?}: {e}"));
        assert!(seen.recv().unwrap().line.starts_with("GET "));

        let (url, _seen) = serve(vec![(401, json!({"error": {"message": "no"}}).to_string())]);
        assert_eq!(test_key_at(p, &key(), model, &url).unwrap_err().kind, Kind::BadKey);

        let none = match p {
            Provider::Claude => vec![(404, json!({"error": {"type": "not_found_error", "message": "no"}}).to_string())],
            Provider::OpenRouter => vec![(200, "{}".into()), (200, r#"{"data": []}"#.into())],
            _ => vec![(200, r#"{"data": []}"#.into())],
        };
        let (url, _seen) = serve(none);
        let e = test_key_at(p, &key(), model, &url).unwrap_err();
        assert!(e.kind == Kind::UnknownModel && e.message.contains("key works"), "{p:?}: {e}");
    }
}

#[test]
fn a_local_server_needs_no_key() {
    let list = json!({"data": [{"id": "qwen4:35b"}]}).to_string();
    let (url, seen) = serve(vec![(200, list.clone()), (200, list), (200, tool_answer(Provider::OpenRouter))]);
    assert_eq!(server_models(&url).unwrap(), ["qwen4:35b"]);
    let mut s = Settings::default();
    (s.local.engine, s.local.server_url) = (Engine::Server, url);
    let chat = crate::connect(&s).unwrap();
    assert!(!chat.is_cloud() && chat.name().contains("qwen4"));
    assert_eq!(chat.chat(&request(), &Cancel::default(), &mut |_| {}).unwrap().stop, Stop::Tools);
    assert!(seen.iter().take(3).all(|r| !r.head.contains("authorization")));
    s.local.server_url = "http://192.168.1.20:11434/v1".into();
    assert!(crate::connect(&s).err().unwrap().message.contains("not on this machine"));
}

#[test]
fn a_local_model_stands_in_only_when_allowed() {
    let list = json!({"data": [{"id": "m"}]}).to_string();
    let (url, _seen) = serve(vec![(200, list)]);
    let mut s = Settings { mode: Mode::Cloud, ..Default::default() };
    (s.local.engine, s.local.server_url) = (Engine::Server, url);
    s.cloud.local_when_offline = false;
    assert!(stand_in(&s).is_none());
    s.cloud.local_when_offline = true;
    assert!(stand_in(&s).is_some_and(|c| !c.is_cloud()));
}
