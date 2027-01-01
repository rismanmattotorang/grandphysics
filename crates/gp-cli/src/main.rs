//! `gp`: everything GrandPhysics does, without the IDE.

mod bench;
mod cited;
mod library;
mod models;
mod serve;

use anyhow::{Context, Result, bail, ensure};
use clap::{Parser, Subcommand, ValueEnum};
use gp_ai::{LeanGate, Mode, Provider, Settings};
use gp_lean::{Decl, Index, ModuleEntry};
use gp_repos::Registry;
use gp_scene::{Params, SceneSpec};
use gp_sim::Scene;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Parser)]
#[command(name = "gp", version, about = "Relearn physics from Lean definitions, in motion")]
struct Cli {
    /// Project folder, the one that holds grandphysics.repos.json.
    #[arg(long, global = true, default_value = ".")]
    root: PathBuf,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List the built-in scenes.
    Scenes,
    /// Run every law check and confirm that every cited Lean declaration exists and says what the scene was written from.
    Check {
        /// Also check these .gpscene.json files.
        files: Vec<PathBuf>,
        /// Also look up every cited name in an index that `lean/GPExport.lean` wrote.
        #[arg(long)]
        exact: Option<PathBuf>,
        /// Take the present text of every cited declaration as read. Reread the scenes that `gp check` names first.
        #[arg(long)]
        accept: bool,
    },
    /// Print one frame as JSON.
    Frame {
        /// A scene id or a .gpscene.json file.
        scene: String,
        #[arg(long, default_value_t = 0.0)]
        t: f64,
        /// Parameter values, such as --set k=12.
        #[arg(long = "set", value_parser = parse_assignment)]
        set: Vec<(String, f64)>,
    },
    /// Search declarations by name and docstring.
    Search {
        query: Vec<String>,
        #[arg(long, default_value_t = 15)]
        limit: usize,
    },
    /// Write the declaration index of a repository as JSON.
    Index {
        #[arg(default_value = "physlib")]
        repo: String,
        #[arg(short, long)]
        out: PathBuf,
        /// Compare with an index that `lean/GPExport.lean` wrote.
        #[arg(long)]
        against: Option<PathBuf>,
    },
    /// Count, for each area of the libraries, what can be read and what a scene draws.
    Coverage,
    /// Write the scene catalog, its Lean bindings and the whole library for the web player.
    Export {
        #[arg(default_value = "web/public/data")]
        dir: PathBuf,
    },
    /// Manage the Lean repositories to learn from.
    #[command(subcommand)]
    Repo(RepoCmd),
    /// Ask a physics question. The model is the one that `gp ai use` chose, a local one by default.
    Ask {
        question: Vec<String>,
        #[command(flatten)]
        with: With,
    },
    /// Manage the models, or let one write a scene or a Lean file.
    #[command(subcommand)]
    Ai(AiCmd),
    /// Serve the simulator, the Lean library and the checks to an AI agent (MCP over stdio).
    Mcp,
    /// Measure the indexer, the renderer and the compute devices.
    Bench {
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
    /// Serve the web player on this machine.
    Serve {
        /// A scene file to show, reloaded when it changes.
        scene: Option<PathBuf>,
        #[arg(long, default_value_t = 4747)]
        port: u16,
        #[arg(long, default_value = "web/dist")]
        web: PathBuf,
    },
}

#[derive(Subcommand)]
enum RepoCmd {
    List,
    /// Register a repository and clone it.
    Add {
        url: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        branch: Option<String>,
    },
    /// Clone at the recorded commit, or fast-forward an existing clone and
    /// report what changed.
    Update {
        name: Option<String>,
    },
}

/// Overrides the settings for one command.
#[derive(clap::Args)]
struct With {
    /// Use this cloud provider, or `local`.
    #[arg(long, value_enum)]
    provider: Option<ProviderArg>,
    /// A model of `gp ai models`.
    #[arg(long)]
    model: Option<String>,
    #[arg(long, value_enum)]
    thinking: Option<ThinkingArg>,
}

#[derive(Subcommand)]
enum KeyCmd {
    /// Read a key from standard input and keep it in the system keychain, after a test.
    Set { provider: CloudArg },
    /// Ask the provider whether it accepts the key. This costs nothing.
    Test { provider: CloudArg },
    /// Delete the key from the system keychain.
    Remove { provider: CloudArg },
}

#[derive(Subcommand)]
enum AiCmd {
    /// Show which AI is in use, what is ready and which keys exist.
    Status,
    /// Choose the AI for every question: `gp ai use local`, or `gp ai use claude --model <id>`.
    Use {
        provider: ProviderArg,
        #[arg(long)]
        model: Option<String>,
        /// With `local`: a server on this machine, such as http://127.0.0.1:11434/v1 for Ollama.
        #[arg(long)]
        server: Option<String>,
    },
    /// Manage the keys of cloud providers.
    #[command(subcommand)]
    Key(KeyCmd),
    /// List the local models and say which of them fit this machine.
    Models,
    /// Download a local model, or continue a download that stopped.
    Download { model: Option<String> },
    /// Read a downloaded model again and compare its checksum.
    Verify { model: Option<String> },
    /// Delete a downloaded model.
    Remove { model: String },
    /// Write a scene, checked before it is saved.
    Scene(DraftArgs),
    /// Write a Lean file, accepted by the Lean kernel before it is saved.
    Lean(DraftArgs),
}

#[derive(clap::Args)]
struct DraftArgs {
    request: String,
    #[arg(short, long)]
    out: PathBuf,
    #[command(flatten)]
    with: With,
    /// How many drafts to allow.
    #[arg(long, default_value_t = 4)]
    rounds: usize,
    /// Lean project to check in. Its modules may then be imported.
    #[arg(long)]
    project: Option<PathBuf>,
    #[arg(long)]
    import: Vec<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum ThinkingArg {
    Quick,
    Balanced,
    Deep,
}

#[derive(Clone, Copy)]
enum Draft {
    Scene,
    Lean,
}

#[derive(Clone, Copy, ValueEnum)]
enum ProviderArg {
    Local,
    Claude,
    Openai,
    Openrouter,
    Deepseek,
}

#[derive(Clone, Copy, ValueEnum)]
enum CloudArg {
    Claude,
    Openai,
    Openrouter,
    Deepseek,
}

impl From<CloudArg> for Provider {
    fn from(a: CloudArg) -> Self {
        match a {
            CloudArg::Claude => Self::Claude,
            CloudArg::Openai => Self::OpenAi,
            CloudArg::Openrouter => Self::OpenRouter,
            CloudArg::Deepseek => Self::DeepSeek,
        }
    }
}

impl ProviderArg {
    fn cloud(self) -> Option<Provider> {
        Some(match self {
            Self::Local => return None,
            Self::Claude => Provider::Claude,
            Self::Openai => Provider::OpenAi,
            Self::Openrouter => Provider::OpenRouter,
            Self::Deepseek => Provider::DeepSeek,
        })
    }
}

impl With {
    /// The saved settings with the changes of this command.
    fn settings(self) -> Result<Settings> {
        let mut s = models::settings();
        match self.provider.map(ProviderArg::cloud) {
            Some(None) => s.mode = Mode::Local,
            Some(Some(p)) => (s.mode, s.cloud.provider) = (Mode::Cloud, p),
            None => {}
        }
        if let Some(m) = self.model {
            models::set_model(&mut s, m)?;
        }
        if let Some(t) = self.thinking {
            s.thinking = match t {
                ThinkingArg::Quick => gp_local::Thinking::Quick,
                ThinkingArg::Balanced => gp_local::Thinking::Balanced,
                ThinkingArg::Deep => gp_local::Thinking::Deep,
            };
        }
        Ok(s)
    }
}

fn parse_assignment(s: &str) -> Result<(String, f64)> {
    let (k, v) = s.split_once('=').context("expected name=value")?;
    Ok((k.into(), v.parse().with_context(|| format!("{v:?} is not a number"))?))
}

fn open_scene(name: &str, params: &Params) -> Result<(SceneSpec, Box<dyn Scene>)> {
    if name.ends_with(".json") {
        let text = std::fs::read_to_string(name).with_context(|| format!("reading {name}"))?;
        return gp_sim::dsl::open(&text, params).map_err(anyhow::Error::msg);
    }
    gp_sim::open(name, params).with_context(|| format!("no scene named {name:?}; see `gp scenes`"))
}

/// Indexes every registered repository that is present on disk.
fn indexes(root: &Path) -> Result<Vec<Index>> {
    let mut all = vec![];
    for r in Registry::load(root)?.repos {
        if let Some(dir) = gp_repos::locate(root, &r.name) {
            all.push(gp_lean::index_tree(&dir, &r.name, &gp_repos::head(&dir)?, None)?.0);
        }
    }
    Ok(all)
}

/// How well the source scan agrees with the elaborated index.
fn compare(scanned: &Index, exact: &Index) {
    let names = |ix: &Index| -> BTreeSet<(String, String)> {
        ix.modules
            .iter()
            .filter(|(m, _)| scanned.modules.contains_key(*m) && exact.modules.contains_key(*m))
            .flat_map(|(m, e)| e.decls.iter().map(move |d| (m.clone(), d.name.clone())))
            .collect()
    };
    let (a, b) = (names(scanned), names(exact));
    let both = a.intersection(&b).count();
    println!("scan {} names, elaborated {}, common {both}", a.len(), b.len());
    let open = |ix: &Index| -> BTreeSet<String> {
        ix.modules.values().flat_map(|e| &e.decls).filter(|d| d.sorry).map(|d| d.name.clone()).collect()
    };
    let (text, term) = (open(scanned), open(exact));
    println!("sorry in the text of {}, under the proof of {}", text.len(), term.len());
    for (label, list) in [("only in the scan", a.difference(&b)), ("only elaborated", b.difference(&a))] {
        for (m, n) in list.take(40) {
            println!("  {label}: {n} ({m})");
        }
    }
}

fn find<'a>(indexes: &'a [Index], name: &str) -> Option<(&'a Index, &'a ModuleEntry, &'a Decl)> {
    indexes.iter().find_map(|ix| ix.find(name).map(|(_, e, d)| (ix, e, d)))
}

fn read_index(file: &Path) -> Result<Index> {
    let text = std::fs::read(file).with_context(|| format!("reading {}", file.display()))?;
    serde_json::from_slice(&text).with_context(|| format!("{} is not an index", file.display()))
}

fn check(root: &Path, files: &[PathBuf], exact: Option<&Path>, accept: bool) -> Result<()> {
    let indexes = indexes(root)?;
    let accepted = cited::accepted()?;
    let mut now = cited::Cited::new();
    let exact = exact.map(read_index).transpose()?;
    if indexes.is_empty() {
        println!("No repository is cloned yet, so Lean names are not checked. Run `gp repo update`.");
    }
    let mut names: Vec<String> = gp_sim::catalog().into_iter().map(|s| s.id).collect();
    names.extend(files.iter().map(|f| f.to_string_lossy().into_owned()));
    let mut problems = 0;
    for name in names {
        let (spec, scene) = open_scene(&name, &Params::new())?;
        println!("{}", spec.title);
        for c in scene.checks() {
            problems += usize::from(!c.holds());
            let mark = if c.holds() { "ok  " } else { "FAIL" };
            println!("  {mark} {:<58} {:>9.2e} <= {:.0e}", c.law, c.residual, c.tolerance);
        }
        for l in spec.lean.iter().filter(|_| !indexes.is_empty()) {
            match find(&indexes, &l.name) {
                Some((_, _, d)) if d.sorry => {
                    problems += 1;
                    println!("  FAIL {} is not fully proved", l.name);
                }
                Some((_, _, d)) if !cited::fits(l.role, d.kind) => {
                    problems += 1;
                    println!("  FAIL {} is a {:?}, which does not fit its role {:?}", l.name, d.kind, l.role);
                }
                Some((ix, e, d)) => {
                    let text = cited::text(l.role, d, &read_source(root, &ix.repo, &e.path)?);
                    // Scene files bring their own citations, which nobody has accepted here.
                    match accepted.get(&l.name).filter(|old| **old != text && !accept && built_in(&name)) {
                        Some(old) => {
                            problems += 1;
                            println!("  FAIL {} says something else now\n       was {old}\n       is  {text}", l.name);
                        }
                        None => println!("  lean {}", l.name),
                    }
                    if built_in(&name) {
                        now.insert(l.name.clone(), text);
                    }
                }
                None => {
                    problems += 1;
                    println!("  FAIL {} does not exist", l.name);
                }
            }
        }
        // The compiler's word: the name is in the built library and nothing under it is `sorry`.
        for (l, ix) in spec.lean.iter().zip(exact.iter().cycle()) {
            match ix.find(&l.name) {
                Some((_, _, d)) if !d.sorry => {}
                found => {
                    problems += 1;
                    let why = if found.is_some() { "rests on sorry" } else { "is not in the compiled library" };
                    println!("  FAIL {} {why}", l.name);
                }
            }
        }
    }
    ensure!(problems == 0, "{problems} problem(s)");
    if accept {
        ensure!(!indexes.is_empty(), "no repository is cloned, so there is nothing to accept");
        cited::accept(root, &now)?;
        println!("The text of {} declarations is accepted.", now.len());
    }
    Ok(())
}

fn built_in(scene: &str) -> bool {
    !scene.ends_with(".json")
}

/// A file of a cloned library.
fn read_source(root: &Path, repo: &str, path: &str) -> Result<String> {
    let at = gp_repos::locate(root, repo).with_context(|| format!("{repo} is not cloned"))?.join(path);
    std::fs::read_to_string(&at).with_context(|| format!("reading {}", at.display()))
}

#[derive(Serialize)]
struct Binding<'a> {
    repo: &'a str,
    path: &'a str,
    source: Option<String>,
    #[serde(flatten)]
    decl: &'a Decl,
}

fn export(root: &Path, dir: &Path) -> Result<()> {
    let registry = Registry::load(root)?;
    let indexes = indexes(root)?;
    let catalog = gp_sim::catalog();
    let mut bindings = BTreeMap::new();
    for name in catalog.iter().flat_map(|s| &s.lean).map(|l| &l.name) {
        let (ix, e, decl) = find(&indexes, name).with_context(|| format!("{name} is not in any cloned repository"))?;
        let url = registry.get(&ix.repo)?.url.trim_end_matches(".git").to_owned();
        let source = url
            .starts_with("https://github.com/")
            .then(|| format!("{url}/blob/{}/{}#L{}", ix.commit, e.path, decl.line));
        bindings.insert(name, Binding { repo: &ix.repo, path: &e.path, source, decl });
    }
    let libraries: Vec<_> = indexes
        .iter()
        .map(|ix| {
            let url = registry.get(&ix.repo).map(|r| r.url.trim_end_matches(".git").to_owned()).unwrap_or_default();
            serde_json::json!({"repo": ix.repo, "url": url, "commit": ix.commit, "stats": ix.stats()})
        })
        .collect();
    std::fs::create_dir_all(dir)?;
    library::write(dir, &library::areas(&indexes, &catalog), |repo, path| read_source(root, repo, path))?;
    std::fs::write(dir.join("catalog.json"), serde_json::to_string(&catalog)?)?;
    std::fs::write(
        dir.join("bindings.json"),
        serde_json::to_string(&serde_json::json!({"libraries": libraries, "decls": bindings}))?,
    )?;
    println!("{} scenes and {} Lean bindings written to {}", catalog.len(), bindings.len(), dir.display());
    Ok(())
}

fn repo(root: &Path, cmd: RepoCmd) -> Result<()> {
    let mut registry = Registry::load(root)?;
    let targets = match cmd {
        RepoCmd::List => {
            for r in &registry.repos {
                let at = gp_repos::locate(root, &r.name);
                let state = at.map_or("not cloned".into(), |d| d.display().to_string());
                println!("{:<16} {}  {}", r.name, r.url, state);
            }
            return Ok(());
        }
        RepoCmd::Add { url, name, branch } => {
            vec![registry.add(&url, name.as_deref(), branch.as_deref())?.name.clone()]
        }
        RepoCmd::Update { name: Some(n) } => vec![registry.get(&n)?.name.clone()],
        RepoCmd::Update { name: None } => registry.repos.iter().map(|r| r.name.clone()).collect(),
    };
    for name in targets {
        let r = registry.get(&name)?.clone();
        let old = match gp_repos::locate(root, &name) {
            Some(dir) => Some(gp_lean::index_tree(&dir, &name, &gp_repos::head(&dir)?, None)?.0),
            None => None,
        };
        let (dir, update) = gp_repos::sync(root, &r)?;
        registry.set_commit(&name, &update.after);
        registry.save(root)?;
        let (new, reused) = gp_lean::index_tree(&dir, &name, &update.after, old.as_ref())?;
        let s = new.stats();
        println!(
            "{name} at {}: {} declarations in {} modules, {reused} files unchanged",
            &update.after[..10],
            s.declarations,
            s.modules
        );
        if let Some(old) = old {
            let d = gp_lean::diff(&old, &new);
            println!("  {} added, {} removed, {} statements changed", d.added.len(), d.removed.len(), d.changed.len());
            for l in gp_sim::catalog().iter().flat_map(|s| s.lean.iter().map(move |l| (s, l))) {
                if d.changed.contains(&l.1.name) || d.removed.contains(&l.1.name) {
                    println!("  review the scene {:?}: {} changed upstream", l.0.title, l.1.name);
                }
            }
        }
    }
    Ok(())
}

/// Declarations that match words of the request, as grounding for the model.
fn context(indexes: &[Index], request: &str) -> String {
    let words: Vec<String> = request
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 4)
        .map(|w| w.trim_end_matches('s').to_lowercase())
        .collect();
    let mut hits: Vec<(usize, &Decl)> = indexes
        .iter()
        .flat_map(|ix| ix.modules.values().flat_map(|m| &m.decls))
        .filter(|d| !d.private && !d.sorry)
        .map(|d| {
            let text = format!("{} {}", d.name, d.doc.as_deref().unwrap_or("")).to_lowercase();
            (words.iter().filter(|w| text.contains(w.as_str())).count(), d)
        })
        .filter(|(score, _)| *score > 0)
        .collect();
    hits.sort_by_key(|(score, d)| (std::cmp::Reverse(*score), d.signature.len()));
    let mut out = String::new();
    for (_, d) in hits.into_iter().take(20) {
        out += &format!("\n- {} {}", d.name, d.signature.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    if out.is_empty() { "\n(none match)".into() } else { out }
}

fn ai(root: &Path, kind: Draft, a: DraftArgs) -> Result<()> {
    let DraftArgs { request, out, with, rounds, project, import } = a;
    ensure!(!out.exists(), "{} already exists; choose another name", out.display());
    let model = &gp_ai::connect(&with.settings()?)?;
    let indexes = indexes(root)?;
    let prompt = format!("{request}\n\nLean declarations that may be relevant:{}", context(&indexes, &request));
    let (text, used) = match kind {
        Draft::Scene => {
            let done = gp_ai::author(model, &gp_ai::scene_system(), &prompt, rounds, |json| {
                let spec = gp_ai::check_scene(json)?;
                if let Some(l) = spec.lean.iter().find(|l| find(&indexes, &l.name).is_none()) {
                    bail!("the Lean declaration {:?} does not exist", l.name);
                }
                Ok(spec)
            })?;
            (done.text, done.rounds)
        }
        Draft::Lean => {
            let command =
                if project.is_some() { vec!["lake".into(), "env".into(), "lean".into()] } else { vec!["lean".into()] };
            let prompt = format!(
                "{prompt}\n\nModules you may import: {}",
                if import.is_empty() { "none".into() } else { import.join(", ") }
            );
            let gate = LeanGate { command, dir: project, allowed_imports: import, timeout: Duration::from_secs(300) };
            let done = gp_ai::author(model, gp_ai::LEAN_SYSTEM, &prompt, rounds, |src| gate.check(src))?;
            println!("The Lean kernel accepted: {}", done.value.join(", "));
            (done.text, done.rounds)
        }
    };
    std::fs::write(&out, text + "\n")?;
    println!("Saved {} after {used} draft(s).", out.display());
    Ok(())
}

fn ask(question: &str, with: With) -> Result<()> {
    use gp_local::*;
    use std::io::{IsTerminal, Write};
    ensure!(!question.trim().is_empty(), "ask a question, such as `gp ask why is the sky blue`");
    let settings = with.settings()?;
    let chat = gp_ai::connect(&settings)?;
    let req = ChatRequest {
        messages: vec![
            Message::system("You are a physics tutor. Explain briefly, with units."),
            Message::user(question),
        ],
        thinking: settings.thinking,
        max_tokens: settings.limits.answer_tokens,
        ..Default::default()
    };
    let live = std::io::stderr().is_terminal();
    let r = chat.chat(&req, &Cancel::default(), &mut |d| match d {
        // Reasoning is for watching, not for the answer that a script reads.
        Delta::Reasoning(t) if live => eprint!("\x1b[2m{t}\x1b[0m"),
        Delta::Text(t) => {
            print!("{t}");
            let _ = std::io::stdout().flush();
        }
        _ => {}
    })?;
    println!();
    ensure!(r.stop == Stop::Done, "the answer was cut off; ask for less at once");
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let root = cli.root.canonicalize().with_context(|| format!("no folder {}", cli.root.display()))?;
    match cli.command {
        Cmd::Scenes => {
            for s in gp_sim::catalog() {
                println!("{:<22} {:<34} {}", s.id, s.title, s.idea);
            }
            Ok(())
        }
        Cmd::Check { files, exact, accept } => check(&root, &files, exact.as_deref(), accept),
        Cmd::Frame { scene, t, set } => {
            ensure!(t.is_finite(), "t must be a finite number");
            let (_, s) = open_scene(&scene, &set.into_iter().collect())?;
            println!("{}", serde_json::to_string(&s.frame(t))?);
            Ok(())
        }
        Cmd::Search { query, limit } => {
            for ix in indexes(&root)? {
                for (module, d) in ix.search(&query.join(" "), limit) {
                    println!(
                        "{} {}\n    {}:{}",
                        d.name,
                        d.signature.split_whitespace().collect::<Vec<_>>().join(" "),
                        module,
                        d.line
                    );
                }
            }
            Ok(())
        }
        Cmd::Index { repo, out, against } => {
            // A registered name, or the path of any Lean project.
            let dir = gp_repos::locate(&root, &repo)
                .or_else(|| Some(PathBuf::from(&repo)).filter(|p| p.is_dir()))
                .with_context(|| format!("{repo} is not cloned; run `gp repo update {repo}`"))?;
            let previous = std::fs::read(&out).ok().and_then(|b| serde_json::from_slice::<Index>(&b).ok());
            let (ix, reused) =
                gp_lean::index_tree(&dir, &repo, &gp_repos::head(&dir).unwrap_or_default(), previous.as_ref())?;
            std::fs::write(&out, serde_json::to_string(&ix)?)?;
            println!("{} declarations, {reused} files unchanged", ix.stats().declarations);
            if let Some(file) = against {
                let exact: Index = read_index(&file)?;
                compare(&ix, &exact);
            }
            Ok(())
        }
        Cmd::Coverage => {
            library::coverage(&library::areas(&indexes(&root)?, &gp_sim::catalog()));
            Ok(())
        }
        Cmd::Export { dir } => export(&root, &root.join(dir)),
        Cmd::Repo(cmd) => repo(&root, cmd),
        Cmd::Ask { question, with } => ask(&question.join(" "), with),
        Cmd::Ai(cmd) => match cmd {
            AiCmd::Status => models::status(),
            AiCmd::Use { provider, model, server } => models::choose_ai(provider.cloud(), model, server),
            AiCmd::Key(KeyCmd::Set { provider }) => models::set_key(provider.into()),
            AiCmd::Key(KeyCmd::Test { provider }) => models::test_key(provider.into()),
            AiCmd::Key(KeyCmd::Remove { provider }) => models::remove_key(provider.into()),
            AiCmd::Models => {
                models::list();
                Ok(())
            }
            AiCmd::Download { model } => models::download(model.as_deref()),
            AiCmd::Verify { model } => models::verify(model.as_deref()),
            AiCmd::Remove { model } => models::remove(&model),
            AiCmd::Scene(a) => ai(&root, Draft::Scene, a),
            AiCmd::Lean(a) => ai(&root, Draft::Lean, a),
        },
        Cmd::Mcp => {
            let (input, output) = (std::io::stdin().lock(), std::io::stdout().lock());
            Ok(gp_mcp::serve(&gp_mcp::Tools::new(root), input, output)?)
        }
        Cmd::Bench { json } => bench::run(&root, json),
        Cmd::Serve { scene, port, web } => serve::run(&root.join(web), scene, port),
    }
}
