//! Talks to a model file: `cargo run --release -p gp-local --example chat -- model.gguf quick "question" ["next question"]`
use gp_local::*;
use std::io::Write;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let engine = LocalEngine::open(a[0].as_ref(), Default::default())?;
    let thinking = match a[1].as_str() {
        "quick" => Thinking::Quick,
        "deep" => Thinking::Deep,
        _ => Thinking::Balanced,
    };
    let mut messages = vec![Message::system("You are a physics tutor. Be brief.")];
    for q in &a[2..] {
        messages.push(Message::user(q));
        let req = ChatRequest { messages: messages.clone(), thinking, max_tokens: 600, ..Default::default() };
        let r = engine.chat(&req, &Cancel::default(), |d| {
            match d {
                Delta::Reading(..) => {}
                Delta::Reasoning(t) => print!("\x1b[2m{t}\x1b[0m"),
                Delta::Text(t) => print!("{t}"),
            }
            let _ = std::io::stdout().flush();
        })?;
        println!("\n[{:?} {:?}]", r.stop, r.usage);
        messages.push(r.message);
    }
    Ok(())
}
