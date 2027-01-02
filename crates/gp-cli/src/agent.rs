//! The assistant in a terminal, and its measurements.

use crate::With;
use anyhow::{Result, ensure};
use gp_agent::eval::{self, Row, Topic};
use gp_agent::{Agent, Ask, Conversation, Event, Host, Learner, Parts};
use gp_ai::{Chat, Settings};
use gp_local::Cancel;
use std::collections::BTreeMap;
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};

struct Terminal {
    /// Reasoning and steps are for watching, not for the answer that a script reads.
    live: bool,
}

impl Host for Terminal {
    fn on(&mut self, event: Event) {
        match event {
            Event::Text(t) => {
                print!("{t}");
                let _ = std::io::stdout().flush();
            }
            Event::Thinking(t) if self.live => eprint!("\x1b[2m{t}\x1b[0m"),
            Event::ToolStarted { title, .. } if self.live => eprintln!("\n\x1b[2m→ {title}\x1b[0m"),
            Event::ToolEnded { ok: false, text, .. } if self.live => eprintln!("\x1b[2m  {text}\x1b[0m"),
            _ => {}
        }
    }
    fn allow(&mut self, what: &str) -> bool {
        if !self.live || !std::io::stdin().is_terminal() {
            return false;
        }
        eprint!("{what}? [y/N] ");
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line).is_ok() && line.trim().eq_ignore_ascii_case("y")
    }
}

fn agent(root: &Path, settings: &Settings) -> Agent {
    let mut agent = Agent::new(root.to_owned());
    agent.learner = settings.privacy.remember.then(Learner::path);
    agent
}

/// Answers one question, or talks until the input ends.
pub fn ask(root: &Path, question: &str, with: With) -> Result<()> {
    let settings = with.settings()?;
    let talking = question.trim().is_empty();
    ensure!(!talking || std::io::stdin().is_terminal(), "ask a question, such as `gp ask why is the sky blue`");
    let chat = gp_ai::connect(&settings)?;
    let agent = agent(root, &settings);
    let mut talk = Conversation::new("terminal".into(), root.to_owned());
    let mut host = Terminal { live: std::io::stderr().is_terminal() };
    let mut say = |text: &str| -> Result<()> {
        let ask = Ask { text, scene: None, attached: "" };
        let stand_in = || gp_ai::chat::stand_in(&settings);
        agent.respond(&*chat, &stand_in, &settings, &mut talk, &ask, &Cancel::default(), &mut host)?;
        println!();
        Ok(())
    };
    if !talking {
        return say(question);
    }
    println!("{} answers. Ask a question, or type /quiz. Ctrl+D ends.", chat.name());
    let mut line = String::new();
    loop {
        print!("\n> ");
        std::io::stdout().flush()?;
        line.clear();
        if std::io::stdin().lock().read_line(&mut line)? == 0 {
            println!();
            return Ok(());
        }
        if !line.trim().is_empty()
            && let Err(e) = say(line.trim())
        {
            eprintln!("{e:#}");
        }
    }
}

#[derive(clap::Args)]
pub struct Eval {
    /// Which half of the questions: `dev` for tuning, `test` for a report, or `all`.
    #[arg(long, default_value = "all")]
    split: String,
    /// Only the questions whose id starts with this.
    #[arg(long, default_value = "")]
    only: String,
    /// The model alone, without evidence, tools and checks.
    #[arg(long)]
    bare: bool,
    #[arg(long)]
    no_evidence: bool,
    #[arg(long)]
    no_tools: bool,
    #[arg(long)]
    no_checks: bool,
    /// Let a local model work out every number itself.
    #[arg(long)]
    no_results: bool,
    /// Only show what the program works out before a local model reads each question. This needs no model.
    #[arg(long)]
    prepared: bool,
    /// Most tokens of reasoning for a local model.
    #[arg(long)]
    thoughts: Option<usize>,
    /// Keep every answer as JSON.
    #[arg(long)]
    out: Option<PathBuf>,
    #[command(flatten)]
    with: With,
}

pub fn measure(root: &Path, a: Eval) -> Result<()> {
    ensure!(matches!(a.split.as_str(), "dev" | "test" | "all"), "--split is dev, test or all");
    if a.prepared {
        let agent = Agent::new(root.to_owned());
        for q in eval::questions().iter().filter(|q| a.split == "all" || q.split == a.split) {
            if let Some((right, text)) = eval::prepared(&agent, q) {
                println!("{} {}\n  {}\n{text}\n", q.id, if right { "right" } else { "WRONG" }, q.question);
            }
        }
        return Ok(());
    }
    let settings = a.with.settings()?;
    let chat = gp_ai::connect(&settings)?;
    let mut agent = Agent::new(root.to_owned());
    agent.parts = Parts {
        evidence: !a.bare && !a.no_evidence,
        tools: !a.bare && !a.no_tools,
        checks: !a.bare && !a.no_checks,
        results: !a.bare && !a.no_results,
        thoughts: a.thoughts,
    };
    if chat.is_cloud() {
        eprintln!("Each question is sent to {} and billed to your key.", chat.name());
    }
    let mut rows: Vec<Row> = vec![];
    for q in eval::questions() {
        if (a.split != "all" && q.split != a.split) || !q.id.starts_with(&a.only) {
            continue;
        }
        let row = eval::ask(&agent, &*chat, &settings, &q)?;
        eprintln!(
            "{:<4} {} {:>5.0} s  {} tool calls",
            row.id,
            if row.right { "right" } else { "WRONG" },
            row.seconds,
            row.steps
        );
        rows.push(row);
        if let Some(out) = &a.out {
            std::fs::write(out, serde_json::to_string_pretty(&rows)?)?;
        }
    }
    ensure!(!rows.is_empty(), "no question was chosen");
    report(&*chat, &rows);
    Ok(())
}

fn report(chat: &dyn Chat, rows: &[Row]) {
    let mut kinds: BTreeMap<Topic, (usize, usize)> = BTreeMap::new();
    for r in rows {
        let k = kinds.entry(r.kind).or_default();
        k.0 += usize::from(r.right);
        k.1 += 1;
    }
    let mut times: Vec<f64> = rows.iter().map(|r| r.seconds).collect();
    times.sort_by(f64::total_cmp);
    println!("{}", chat.name());
    for (k, (right, all)) in &kinds {
        println!("  {:<12} {right} of {all}", format!("{k:?}").to_lowercase());
    }
    let right = rows.iter().filter(|r| r.right).count();
    println!(
        "  all          {right} of {} ({:.0} %), half of the answers within {:.0} s",
        rows.len(),
        100.0 * right as f64 / rows.len() as f64,
        times[times.len() / 2]
    );
    if let Some(device) = chat.device() {
        println!("  {device}");
    }
}
