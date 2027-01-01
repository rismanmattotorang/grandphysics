//! `gp ai models` and its neighbors: the local models on this machine.

use anyhow::{Context, Result, bail, ensure};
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
    println!("{}\n", machine.summary());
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
    println!("\nModels are kept in {}", store.dir().display());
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
