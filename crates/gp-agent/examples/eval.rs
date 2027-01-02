//! Asks the questions of `eval/questions.json` and grades the answers by rule.
//!
//! `cargo run --release -p gp-agent --example eval -- [options]`, run in the project folder:
//!
//! - `--split=dev|test`, `--help-level=none|tools|full`, `--thinking=quick|balanced|deep`
//! - `--model=<id>` for a local model, or `--provider=claude` for a cloud one with your key
//! - `--shard=0/4` for a quarter of the questions, `--only=a01,a02`, `--out=<file>` for one JSON line each

use gp_agent::{Answer, Assistant, Event, Help, Limits, gate};
use gp_ai::{Mode, Provider, Settings};
use gp_local::{Cancel, Thinking};
use serde::Deserialize;
use serde_json::json;
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

#[derive(Deserialize)]
struct Question {
    id: String,
    split: String,
    kind: String,
    question: String,
    formula: Option<String>,
    #[serde(default)]
    tolerance: f64,
    #[serde(default)]
    right: String,
    #[serde(default)]
    wrong: String,
    #[serde(default)]
    gold: Vec<String>,
}

const FORMAT: &str = "End with one line that starts with \"Answer:\" and has only the result.";

/// The line that the question asks for, or the whole text when the model forgot it.
fn result(text: &str) -> &str {
    let low = text.to_lowercase();
    // Lower case can change the length of a few letters, and then the whole text is graded.
    low.rfind("answer:").filter(|_| low.len() == text.len()).map_or(text, |i| &text[i + 7..])
}

fn right(q: &Question, text: &str) -> bool {
    let line = result(text);
    if let Some(f) = &q.formula {
        let want = gp_sim::dsl::calculate(f).expect("the questions are tested").last().unwrap().1;
        // The result stands last when the model wrote its steps into the line.
        let got = gate::numbers(line).last().map(|n| n.1);
        return got.is_some_and(|g| ((g - want) / want).abs() <= q.tolerance);
    }
    let has = |w: &str| {
        w.split('|').any(|w| line.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|x| x.starts_with(w)))
    };
    if !q.right.is_empty() {
        return has(&q.right) && !has(&q.wrong);
    }
    // One name only, as the question asks. A list of guesses is no answer.
    let names = gate::names(line);
    names.len() == 1 && q.gold.iter().any(|g| names.contains(g))
}

fn main() -> anyhow::Result<()> {
    let option = |name: &str| std::env::args().find_map(|a| a.strip_prefix(&format!("--{name}=")).map(str::to_owned));
    let help = match option("help-level").as_deref() {
        Some("none") => Help::None,
        Some("tools") => Help::Tools,
        _ => Help::Full,
    };
    let thinking = match option("thinking").as_deref() {
        Some("balanced") => Thinking::Balanced,
        Some("deep") => Thinking::Deep,
        _ => Thinking::Quick,
    };
    let split = option("split").unwrap_or("dev".into());
    let only = option("only");
    let shard = option("shard").unwrap_or("0/1".into());
    let (part, parts) = shard.split_once('/').expect("--shard=0/4");
    let (part, parts): (usize, usize) = (part.parse()?, parts.parse()?);
    let mut settings = Settings::default();
    settings.local.model = option("model");
    settings.local.context = 16_384;
    if let Some(p) = option("provider") {
        settings.mode = Mode::Cloud;
        settings.cloud.provider = Provider::ALL.into_iter().find(|x| x.id() == p).expect("a provider");
    }
    let all: Vec<Question> = serde_json::from_str(include_str!("../eval/questions.json"))?;
    let all: Vec<_> = all
        .into_iter()
        .filter(|q| match &only {
            Some(o) => o.split(',').any(|i| i == q.id),
            None => q.split == split,
        })
        .enumerate()
        .filter(|(i, _)| i % parts == part)
        .map(|(_, q)| q)
        .collect();
    let tools = Arc::new(gp_mcp::Tools::new(".".into()));
    tools.knowledge();
    let chat = gp_ai::connect(&settings)?;
    let mut out = option("out").map(std::fs::File::create).transpose()?;
    let quiet = option("quiet").is_some();
    let (mut good, mut seconds) = (0, 0.0);
    for q in &all {
        let began = Instant::now();
        let mut log = vec![];
        let limits = Limits { thinking, steps: 8, answer_tokens: 1024 };
        let text = format!("{} {FORMAT}", q.question);
        let assistant = Assistant::new(tools.clone());
        let r =
            assistant.answer(&*chat, help, limits, &mut vec![], &text, None, &Cancel::default(), &mut |e| match e {
                Event::Call(c) => log.push(format!("  call {} {}", c.name, c.args)),
                Event::Result { text, .. } => {
                    log.push(format!("  -> {}", text.chars().take(400).collect::<String>().replace('\n', " | ")))
                }
                Event::Refused(f) => log.push(format!("  refused {f:?}")),
                _ => {}
            });
        let (a, error) = match r {
            Ok(a) => (a, String::new()),
            Err(e) => (Answer::default(), e.to_string()),
        };
        let ok = right(q, &a.text);
        let s = began.elapsed().as_secs_f64();
        good += ok as usize;
        seconds += s;
        println!(
            "{} {} {:<8} {s:>5.0} s {} steps  {}",
            if ok { "right" } else { "WRONG" },
            q.id,
            q.kind,
            a.steps,
            result(&a.text).trim().replace('\n', " ").chars().take(90).collect::<String>()
        );
        if !ok && !quiet {
            println!("  Q {}\n{}\n  A {} {error}\n  faults {:?}", q.question, log.join("\n"), a.text, a.faults);
        }
        if let Some(f) = &mut out {
            writeln!(
                f,
                "{}",
                json!({"id": q.id, "kind": q.kind, "split": q.split, "model": chat.name(), "help": format!("{help:?}"), "thinking": thinking, "right": ok, "seconds": s, "steps": a.steps, "faults": a.faults.len(), "read": a.usage.input - a.usage.cached, "written": a.usage.output, "answer": a.text, "error": error})
            )?;
        }
    }
    println!(
        "{help:?} {thinking:?} {}: {good} of {} right, {:.0} s for each",
        chat.name(),
        all.len(),
        seconds / all.len().max(1) as f64
    );
    Ok(())
}
