//! `gp ai models`, `status`, `use` and `key`: which AI answers, and what it needs.

use anyhow::{Context, Result, bail, ensure};
use gp_ai::keys::{self, Secret, Source};
use gp_ai::settings::Engine;
use gp_ai::{Mode, Provider, Settings, chat, cloud, meter};
use gp_local::store::{State, size};
use gp_local::{Cancel, Fit, Machine, ModelSpec, Store, catalog};
use std::io::{IsTerminal, Write};
use std::time::Instant;

/// A model by id, or the best one for this machine.
pub fn choose(id: Option<&str>) -> Result<&'static ModelSpec> {
    match id {
        Some(id) => catalog::find(id).with_context(|| format!("no model named {id:?}; see `gp ai models`")),
        None => catalog::default_for(&Machine::detect())
            .context("this machine has too little memory for a local model. Use a cloud provider instead"),
    }
}

/// The file of a model that is ready to run.
pub fn ready(id: Option<&str>) -> Result<(&'static ModelSpec, std::path::PathBuf)> {
    let (m, store) = (choose(id)?, Store::default());
    ensure!(
        store.state(m) == State::Ready,
        "{} is not downloaded ({}). Run `gp ai download {}`",
        m.name,
        size(m.bytes),
        m.id
    );
    Ok((m, store.path(m)))
}

pub fn list() {
    let (machine, store) = (Machine::detect(), Store::default());
    println!("{}", machine.summary());
    println!("Memory is read at {:.0} GB/s. The engine uses {}.\n", machine.bandwidth / 1e9, machine.kernels);
    let default = catalog::default_for(&machine).map(|m| &m.id);
    for m in catalog::all() {
        let state = match store.state(m) {
            State::Ready => "ready".to_owned(),
            State::Partial(n) => format!("{} of {} downloaded", size(n), size(m.bytes)),
            State::Missing => format!("{} to download", size(m.bytes)),
        };
        let fit = match m.fit(&machine) {
            Fit::Good => "fits",
            Fit::Slow => "fits, but slow here",
            Fit::TooLarge => "needs more memory",
        };
        let mark = if Some(&m.id) == default { "  (default)" } else { "" };
        println!("{:<24} {fit}; {state}{mark}", m.id);
        println!("    {} By {}, {}.", m.about, m.maker, m.license);
        let scores: Vec<_> = m.scores.iter().map(|(n, s)| format!("{n} {s}")).collect();
        if !scores.is_empty() {
            println!("    The maker reports: {}.", scores.join(", "));
        }
    }
    println!("\nModels are kept in {}\n", store.dir().display());
    for p in cloud::providers() {
        println!("{} (cloud, `--provider {}`). {}", p.name, p.id.id(), p.note);
        for m in &p.models {
            println!("    {:<32} {}", m.id, m.about);
        }
    }
}

pub fn download(id: Option<&str>) -> Result<()> {
    let (m, store) = (choose(id)?, Store::default());
    if store.state(m) == State::Ready {
        println!("{} is already here: {}", m.name, store.path(m).display());
        return Ok(());
    }
    println!("{} from huggingface.co/{} ({}, {})", m.name, m.repo, size(m.bytes), m.license);
    let (live, mut shown, began) = (std::io::stderr().is_terminal(), Instant::now(), Instant::now());
    let mut first = None;
    let path = store.download(m, &Cancel::default(), |n| {
        let first = *first.get_or_insert(n);
        if live && (shown.elapsed().as_millis() > 200 || n == m.bytes) {
            shown = Instant::now();
            let rate = (n - first) as f64 / began.elapsed().as_secs_f64().max(0.1);
            let left = (m.bytes - n) as f64 / rate.max(1.0);
            eprint!("\r  {:>3}%  {}/s  {left:>4.0} s left   ", n * 100 / m.bytes, size(rate as u64));
            let _ = std::io::stderr().flush();
        }
    });
    if live {
        eprintln!();
    }
    println!("Verified and saved to {}", path?.display());
    Ok(())
}

pub fn verify(id: Option<&str>) -> Result<()> {
    let (m, _) = ready(id)?;
    if !Store::default().verify(m)? {
        bail!("{} is damaged. Run `gp ai remove {}` and download it again", m.name, m.id);
    }
    println!("{} is intact.", m.name);
    Ok(())
}

pub fn remove(id: &str) -> Result<()> {
    let m = choose(Some(id))?;
    println!("Removed {}, which frees {}.", m.name, size(Store::default().remove(m)?));
    Ok(())
}

pub fn settings() -> Settings {
    let (s, note) = Settings::load(&Settings::path());
    if let Some(note) = note {
        eprintln!("{note}");
    }
    s
}

/// Sets the model of the AI that the settings choose.
pub fn set_model(s: &mut Settings, model: String) -> Result<()> {
    match (s.mode, s.local.engine) {
        (Mode::Cloud, _) => {
            s.cloud.models.insert(s.cloud.provider, model);
        }
        (Mode::Local, Engine::Server) => s.local.server_model = model,
        (Mode::Local, Engine::BuiltIn) => s.local.model = Some(choose(Some(&model))?.id.clone()),
    }
    Ok(())
}

pub fn choose_ai(
    provider: Option<Provider>,
    model: Option<String>,
    server: Option<String>,
    gpu: Option<bool>,
) -> Result<()> {
    let mut s = settings();
    match provider {
        Some(p) => {
            ensure!(server.is_none(), "--server goes with `gp ai use local`");
            (s.mode, s.cloud.provider) = (Mode::Cloud, p);
        }
        None => {
            s.mode = Mode::Local;
            s.local.engine = if server.is_some() { Engine::Server } else { Engine::BuiltIn };
            if let Some(url) = server {
                let models = chat::server_models(&url)?;
                println!("The server offers: {}", models.join(", "));
                (s.local.server_url, s.local.server_model) = (url, String::new());
            }
        }
    }
    if let Some(on) = gpu {
        ensure!(provider.is_none(), "--gpu goes with `gp ai use local`");
        ensure!(!on || cfg!(feature = "gpu"), "this program was built without support for graphics processors");
        s.local.gpu = on;
    }
    if let Some(m) = model {
        set_model(&mut s, m)?;
    }
    s.save(&Settings::path()).with_context(|| format!("saving {}", Settings::path().display()))?;
    status()
}

pub fn status() -> Result<()> {
    let s = settings();
    match (s.mode, s.local.engine) {
        (Mode::Local, Engine::BuiltIn) => match chat::local_choice(&s, &Store::default()) {
            Ok(m) => {
                println!("Local AI with {}. Nothing leaves this machine.", m.name);
                if s.local.gpu {
                    println!("A graphics processor reads prompts when it is faster.");
                }
            }
            Err(e) => println!("Local AI, not ready. {} Run `gp ai download`.", e.message),
        },
        (Mode::Local, Engine::Server) => println!("Local AI through the server at {}.", s.local.server_url),
        (Mode::Cloud, _) => {
            let p = s.cloud.provider;
            println!(
                "Cloud AI: {} with {}. Questions are sent to {}.",
                p.info().name,
                s.cloud.model(p),
                p.info().maker
            );
            let (used, limit) = (meter::today(&meter::path()).tokens, s.limits.cloud_tokens_per_day);
            let limit = if limit == 0 { "no limit".into() } else { format!("a limit of {limit}") };
            println!("{used} tokens used today, with {limit}.");
        }
    }
    let mut unavailable = None;
    for p in Provider::ALL {
        let state = match keys::find(p) {
            Ok(Some((k, Source::Environment))) => format!("key {} from {}", k.hint(), p.info().key_var),
            Ok(Some((k, Source::Keychain))) => format!("key {} from the keychain", k.hint()),
            Ok(None) => "no key".into(),
            Err(e) => {
                unavailable = Some(e.message);
                "no key".into()
            }
        };
        println!("    {:<12} {state}", p.info().name);
    }
    if let Some(why) = unavailable {
        println!("{why}");
    }
    println!("Settings: {}", Settings::path().display());
    Ok(())
}

pub fn set_key(p: Provider) -> Result<()> {
    let info = p.info();
    if std::io::stdin().is_terminal() {
        println!("Create a key at {}, paste it here and press Enter.", info.key_page);
    }
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    let key = Secret::new(&line)?;
    chat::test_key(p, &key, settings().cloud.model(p))?;
    keys::save(p, &key)?;
    println!("{} accepted the key. It is in the system keychain.", info.name);
    Ok(())
}

pub fn test_key(p: Provider) -> Result<()> {
    let (key, _) = keys::find(p)?.with_context(|| format!("there is no key for {}", p.info().name))?;
    let s = settings();
    chat::test_key(p, &key, s.cloud.model(p))?;
    println!("{} accepts the key for {}.", p.info().name, s.cloud.model(p));
    Ok(())
}

pub fn remove_key(p: Provider) -> Result<()> {
    let found = keys::remove(p)?;
    println!("{}", if found { "The key is deleted." } else { "There was no key in the keychain." });
    Ok(())
}
