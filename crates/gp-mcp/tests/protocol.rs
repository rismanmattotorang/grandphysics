//! Talks to the server the way an agent does, in both protocol eras.

use gp_mcp::{Tools, answer};
use serde_json::{Value, json};
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gp-mcp-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("lakefile.toml"), "name = \"demo\"\n").unwrap();
    std::fs::write(
        dir.join("Demo.lean"),
        "/-- Twice a number. -/\ndef Demo.twice (n : Nat) : Nat := n + n\n\n\
         /-- Twice a number is even. -/\ntheorem Demo.twice_even (n : Nat) :\n    Demo.twice n % 2 = 0 := by\n  unfold Demo.twice; omega\n",
    )
    .unwrap();
    dir
}

fn ask(tools: &Tools, method: &str, params: Value) -> Value {
    answer(tools, &json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params}).to_string()).unwrap()
}

/// The structured answer, or the message of a refusal.
fn call(tools: &Tools, name: &str, arguments: Value) -> Result<Value, String> {
    let r = ask(tools, "tools/call", json!({"name": name, "arguments": arguments}));
    let r = &r["result"];
    if r["isError"] == true {
        Err(r["content"][0]["text"].as_str().unwrap().into())
    } else {
        // Both forms of the answer say the same.
        assert_eq!(r["content"][0]["text"], r["structuredContent"].to_string());
        Ok(r["structuredContent"].clone())
    }
}

#[test]
fn both_protocol_eras_work() {
    let tools = Tools::new(std::env::temp_dir());
    for (asked, agreed) in [("2025-06-18", "2025-06-18"), ("1999-01-01", "2025-11-25")] {
        let r = ask(&tools, "initialize", json!({"protocolVersion": asked, "capabilities": {}}));
        assert_eq!(r["result"]["protocolVersion"], agreed);
        assert!(r["result"].get("resultType").is_none());
    }
    let meta = |v: &str| json!({"_meta": {"io.modelcontextprotocol/protocolVersion": v}});
    let found = ask(&tools, "server/discover", meta("2026-07-28"));
    assert_eq!(found["result"]["supportedVersions"], json!(["2026-07-28"]));
    let listed = ask(&tools, "tools/list", meta("2026-07-28"));
    assert_eq!(listed["result"]["resultType"], "complete");
    assert!(listed["result"]["ttlMs"].is_number() && listed["result"]["cacheScope"].is_string());
    let old = ask(&tools, "tools/list", meta("1900-01-01"));
    assert_eq!(old["error"]["code"], -32022);
    assert_eq!(old["error"]["data"]["supported"], json!(["2026-07-28"]));
    assert_eq!(ask(&tools, "nope", json!({}))["error"]["code"], -32601);
    assert_eq!(answer(&tools, "{").unwrap()["error"]["code"], -32700);
    assert!(answer(&tools, r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
}

#[test]
fn every_tool_answers() {
    let root = folder("tools");
    let tools = Tools::new(root.clone());
    let scenes = call(&tools, "list_scenes", json!({})).unwrap();
    assert!(scenes["scenes"].as_array().unwrap().len() >= 20);
    // The list shows a question and never its answer.
    assert!(scenes.to_string().contains("You move the planet") && !scenes.to_string().contains("Kepler's third law"));

    let run = call(&tools, "run_scene", json!({"scene": "orbit", "params": {"a": 1.0}, "t": 2.0})).unwrap();
    assert!(run["laws"].as_array().unwrap().iter().all(|l| l["holds"] == true));

    let s = call(
        &tools,
        "sweep",
        json!({"scene": "harmonic-oscillator", "slider": "m", "reading": "Period", "points": 4, "from": 1, "to": 4, "params": {"k": 1}}),
    )
    .unwrap();
    for p in s["points"].as_array().unwrap() {
        let (m, period) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
        assert!((period - std::f64::consts::TAU * m.sqrt()).abs() < 1e-9);
    }
    assert!(s["worst_law"].as_f64().unwrap() <= 1.0);
    assert_eq!(call(&tools, "judge_challenge", json!({"scene": "orbit"})).unwrap()["right"], "Eight times");

    let found = call(&tools, "find_knowledge", json!({"question": "is twice a number even"})).unwrap();
    let all = found["passages"].as_array().unwrap();
    let p = all.iter().find(|p| p["id"] == "decl:Demo.twice_even").unwrap();
    assert!(p["source"].as_str().unwrap().ends_with(".lean") && p["line"].as_u64() > Some(0) && p["why"] != "");
    let links = call(&tools, "related", json!({"id": "Demo.twice_even"})).unwrap();
    assert!(links["links"].as_array().unwrap().iter().any(|l| l["id"] == "decl:Demo.twice"), "{links}");

    let hits = call(&tools, "search_declarations", json!({"query": "twice even"})).unwrap();
    assert_eq!(hits["declarations"][0]["name"], "Demo.twice_even");
    let read = call(&tools, "read_declaration", json!({"name": "Demo.twice_even"})).unwrap();
    assert!(read["source"].as_str().unwrap().ends_with("omega") && read["proof_is_complete"] == true);

    let format = call(&tools, "scene_format", json!({})).unwrap();
    let text = format["format"].as_str().unwrap();
    let example = text.split("```json\n").nth(1).unwrap().split("\n```").next().unwrap();
    // The example cites PhysLib, which this folder does not have.
    let mut example: Value = serde_json::from_str(example).unwrap();
    example["lean"] = json!([]);
    let good = example.to_string();
    assert_eq!(call(&tools, "check_scene", json!({"file": good})).unwrap()["accepted"], true);
    let saved = call(&tools, "save_scene", json!({"file": good})).unwrap();
    assert_eq!(std::fs::read_to_string(root.join(saved["path"].as_str().unwrap())).unwrap(), good);
    assert!(call(&tools, "save_scene", json!({"file": good})).is_err(), "a file is never replaced");

    // Wrong scenes are refused, each for its own reason.
    example["lean"] = json!([{"name": "Demo.invented", "role": "checks", "note": ""}]);
    assert!(call(&tools, "check_scene", json!({"file": example.to_string()})).unwrap_err().contains("does not exist"));
    example["lean"] = json!([]);
    example["conserved"][0]["tolerance"] = json!(1e-30);
    assert!(call(&tools, "save_scene", json!({"file": example.to_string()})).unwrap_err().contains("tolerance"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn wrong_arguments_are_explained() {
    let tools = Tools::new(std::env::temp_dir());
    for (tool, arguments, part) in [
        ("run_scene", json!({"scene": "orbit", "params": {"mass": 1}}), "This scene has: gm, a, e"),
        ("run_scene", json!({"scene": "orbit", "params": {"e": 7}}), "outside its range"),
        ("run_scene", json!({}), "either"),
        ("sweep", json!({"scene": "orbit", "slider": "a", "reading": "Colour"}), "Period"),
        ("search_declarations", json!({"q": "x"}), "do not fit"),
        ("find_knowledge", json!({"question": "x", "scene": "moon"}), "list_scenes"),
        ("related", json!({"id": "decl:Nothing"}), "find_knowledge"),
        ("check_lean", json!({"source": "theorem a : 1 = 1 := rfl", "imports": ["Lean.Elab"]}), "may not be imported"),
        ("check_lean", json!({"source": "theorem a : False := sorry"}), "not allowed"),
    ] {
        let e = call(&tools, tool, arguments).unwrap_err();
        assert!(e.contains(part), "{tool}: {e}");
    }
    assert_eq!(ask(&tools, "tools/call", json!({"name": "rm"}))["error"]["code"], -32602);
}

#[test]
fn roles_take_their_argument() {
    let tools = Tools::new(std::env::temp_dir());
    let names = ask(&tools, "prompts/list", json!({}));
    let names = names["result"]["prompts"].as_array().unwrap();
    assert_eq!(names.len(), 5);
    let listed = ask(&tools, "tools/list", json!({}))["result"]["tools"].to_string();
    for p in names {
        let argument = p["arguments"][0]["name"].as_str().unwrap();
        let got = ask(&tools, "prompts/get", json!({"name": p["name"], "arguments": {argument: "tides {}"}}));
        let text = got["result"]["messages"][0]["content"]["text"].as_str().unwrap();
        assert!(text.contains("tides {}"));
        // A role may only name tools that exist.
        for word in text.split(|c: char| !(c.is_ascii_lowercase() || c == '_')).filter(|w| w.contains('_')) {
            assert!(word == "worst_law" || listed.contains(&format!("\"{word}\"")), "{word}");
        }
        assert_eq!(ask(&tools, "prompts/get", json!({"name": p["name"]}))["error"]["code"], -32602);
    }
}

/// Runs only where Lean is installed: set `GP_LEAN` to a `lean` binary.
#[test]
fn the_kernel_decides() {
    if std::env::var_os("GP_LEAN").is_none() {
        return;
    }
    let tools = Tools::new(std::env::temp_dir());
    let good = "theorem energy (k u : Int) : (k + u) - u = k := by omega";
    assert_eq!(call(&tools, "check_lean", json!({"source": good})).unwrap()["theorems"], json!(["energy"]));
    let bad = "theorem energy (k u : Int) : (k + u) - u = u := by omega";
    assert!(call(&tools, "check_lean", json!({"source": bad})).unwrap_err().contains("rejected"));
}
