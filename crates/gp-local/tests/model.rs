//! Runs a real model, so it needs one: `GP_TEST_MODEL=model.gguf cargo test --release -p gp-local --test model`

use gp_local::*;
use serde_json::json;
use std::sync::mpsc::channel;

fn engine() -> Option<LocalEngine> {
    let Some(path) = std::env::var_os("GP_TEST_MODEL") else {
        eprintln!("skipped: set GP_TEST_MODEL to a model file");
        return None;
    };
    Some(LocalEngine::open(path.as_ref(), EngineConfig::default()).unwrap())
}

fn ask(text: &str) -> ChatRequest {
    ChatRequest {
        messages: vec![Message::system("You are a physics tutor. Answer in one sentence."), Message::user(text)],
        thinking: Thinking::Quick,
        max_tokens: 60,
        ..Default::default()
    }
}

#[test]
fn a_real_model_works_end_to_end() {
    let Some(engine) = engine() else { return };
    let none = Cancel::default();

    // The answer arrives in pieces that add up to the reply.
    let (mut seen, mut pieces) = (String::new(), 0);
    let first = ask("What is the SI unit of force?");
    let r = engine
        .chat(&first, &none, |d| {
            if let Delta::Text(t) = d {
                seen.push_str(&t);
                pieces += 1;
            }
        })
        .unwrap();
    assert_eq!(seen.trim(), r.message.text.trim());
    assert!(pieces > 3 && seen.to_lowercase().contains("newton"), "{seen}");

    // The same question gets the same answer, and the prompt is not read again.
    let again = engine.chat(&first, &none, |_| {}).unwrap();
    assert_eq!(again.message.text, r.message.text);
    assert!(again.usage.cached * 2 > again.usage.input, "{:?}", again.usage);

    // A tool call comes back as data.
    let tools = vec![ToolSpec {
        name: "calculate".into(),
        description: "Evaluates an arithmetic formula exactly. Always use it for arithmetic.".into(),
        parameters: json!({"type": "object", "properties": {"formula": {"type": "string"}}, "required": ["formula"]}),
    }];
    let req = ChatRequest { tools, ..ask("Use the calculate tool to work out 0.5 * 3 * 12^2.") };
    let r = engine.chat(&req, &none, |_| {}).unwrap();
    assert_eq!(r.stop, Stop::Tools, "{:?}", r.message);
    assert_eq!(r.message.calls[0].name, "calculate");
    assert!(r.message.calls[0].args["formula"].is_string());

    // Two conversations at once do not mix.
    std::thread::scope(|s| {
        let a = s.spawn(|| engine.chat(&ask("What is the SI unit of energy?"), &none, |_| {}).unwrap());
        let b = s.spawn(|| engine.chat(&ask("What is the SI unit of power?"), &none, |_| {}).unwrap());
        assert!(a.join().unwrap().message.text.to_lowercase().contains("joule"));
        assert!(b.join().unwrap().message.text.to_lowercase().contains("watt"));
    });

    // Cancelling stops within a step and keeps what was written.
    let cancel = Cancel::default();
    let (stop, c) = (cancel.clone(), channel::<()>());
    let req = ChatRequest { max_tokens: 2000, ..ask("Write a long essay on the history of mechanics.") };
    let r = engine
        .chat(&req, &cancel, |d| {
            if matches!(d, Delta::Text(_)) {
                stop.cancel();
                let _ = c.0.send(());
            }
        })
        .unwrap();
    assert_eq!(r.stop, Stop::Cancelled);
    assert!(r.usage.output < 50, "{:?}", r.usage);

    // Too long a conversation is refused with advice, and the engine goes on.
    let e = engine.chat(&ask(&"word ".repeat(20_000)), &none, |_| {}).unwrap_err().to_string();
    assert!(e.contains("Start a new one"), "{e}");
    assert!(engine.chat(&first, &none, |_| {}).is_ok());
}

#[test]
fn reasoning_stops_at_its_budget_and_an_answer_follows() {
    let Some(engine) = engine() else { return };
    let req = ChatRequest {
        thinking: Thinking::Balanced,
        reasoning_limit: Some(80),
        max_tokens: 200,
        ..ask("A stone falls from rest for 3 s with g = 9.81 m/s². How fast is it?")
    };
    let r = engine.chat(&req, &Cancel::default(), |_| {}).unwrap();
    assert!(!r.message.reasoning.is_empty() && !r.message.text.is_empty(), "{:?}", r.message);
    assert!(r.usage.output <= 300, "{:?}", r.usage);
}
