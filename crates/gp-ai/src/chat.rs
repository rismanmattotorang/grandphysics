//! One way to talk to any model, on this machine or in the cloud.

use crate::cloud::Provider;
use crate::keys::{self, Secret};
use crate::problem::{Kind, Problem, Result};
use crate::settings::{Engine, Mode, Settings};
use crate::{claude, completions, responses};
use gp_local::store::State;
use gp_local::{
    Cancel, ChatRequest, Delta, EngineConfig, LocalEngine, Machine, ModelSpec, Reply, Stop, Store, catalog,
};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::Duration;

pub trait Chat: Send + Sync {
    /// Answers a conversation. `on` sees each piece as it arrives.
    fn chat(&self, req: &ChatRequest, cancel: &Cancel, on: &mut dyn FnMut(Delta)) -> Result<Reply>;
    /// The model, for people.
    fn name(&self) -> String;
    /// Whether the conversation leaves this machine.
    fn is_cloud(&self) -> bool {
        false
    }
    /// Whether the model is small and needs the help that [`Chat`] users give to small models.
    fn is_small(&self) -> bool {
        false
    }
    fn uses_tools(&self) -> bool {
        true
    }
    /// Tokens that one conversation can hold.
    fn context(&self) -> usize {
        200_000
    }
    /// What a graphics processor does for a local model, for people.
    fn device(&self) -> Option<String> {
        None
    }
}

struct Local {
    engine: LocalEngine,
    spec: &'static ModelSpec,
}

impl Chat for Local {
    fn chat(&self, req: &ChatRequest, cancel: &Cancel, on: &mut dyn FnMut(Delta)) -> Result<Reply> {
        self.engine.chat(req, cancel, on).map_err(|e| {
            let text = format!("{e:#}");
            let kind = if text.contains("Start a new one") { Kind::TooLong } else { Kind::Other };
            Problem::new(kind, text + ".")
        })
    }
    fn name(&self) -> String {
        self.spec.name.clone()
    }
    fn is_small(&self) -> bool {
        true
    }
    fn uses_tools(&self) -> bool {
        self.spec.tools
    }
    fn context(&self) -> usize {
        self.engine.context()
    }
    fn device(&self) -> Option<String> {
        self.engine.device()
    }
}

/// How the thread of a request sends pieces to its caller. False means that the caller is gone.
pub(crate) type Emit<'a> = &'a mut dyn FnMut(Delta) -> bool;

/// A connection to a provider. It runs on a thread of its own, so that cancelling never waits for the network.
pub(crate) trait Connection: Send + Sync + 'static {
    fn send(&self, req: &ChatRequest, emit: Emit) -> Result<Reply>;
}

enum Event {
    Delta(Delta),
    Done(Result<Reply>),
}

struct Remote {
    connection: Arc<dyn Connection>,
    name: String,
    cloud: bool,
    context: usize,
}

impl Chat for Remote {
    fn chat(&self, req: &ChatRequest, cancel: &Cancel, on: &mut dyn FnMut(Delta)) -> Result<Reply> {
        let (out, events): (Sender<Event>, _) = channel();
        let (connection, request) = (self.connection.clone(), req.clone());
        std::thread::spawn(move || {
            let done = connection.send(&request, &mut |d| out.send(Event::Delta(d)).is_ok());
            let _ = out.send(Event::Done(done));
        });
        let (mut text, mut reasoning) = (String::new(), String::new());
        loop {
            match events.recv_timeout(Duration::from_millis(50)) {
                Ok(Event::Delta(d)) => {
                    match &d {
                        Delta::Text(t) => text += t,
                        Delta::Reasoning(t) => reasoning += t,
                        Delta::Reading(..) => {}
                    }
                    on(d);
                }
                Ok(Event::Done(r)) => return r,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(Problem::new(Kind::Other, "The connection ended without an answer."));
                }
            }
            if cancel.is_cancelled() {
                let mut message = gp_local::Message::assistant(text);
                message.reasoning = reasoning;
                return Ok(Reply { message, stop: Stop::Cancelled, usage: Default::default() });
            }
        }
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn is_cloud(&self) -> bool {
        self.cloud
    }
    fn is_small(&self) -> bool {
        !self.cloud
    }
    fn context(&self) -> usize {
        self.context
    }
}

/// What [`gp_local::Message::raw`] holds: the provider's own form of a message, and who wrote it.
/// Another model cannot read it, so it is used only with the model it came from.
pub(crate) fn raw(by: &str, content: Value) -> Option<Value> {
    Some(json!({"by": by, "content": content}))
}

pub(crate) fn own<'a>(m: &'a gp_local::Message, by: &str) -> Option<&'a Value> {
    m.raw.as_ref().filter(|r| r["by"] == by).map(|r| &r["content"])
}

/// The local model that the settings name, or the best one that is downloaded and fits.
pub fn local_choice(s: &Settings, store: &Store) -> Result<&'static ModelSpec> {
    let ready = |m: &ModelSpec| store.state(m) == State::Ready;
    if let Some(m) = s.local.model.as_deref().and_then(catalog::find) {
        return if ready(m) {
            Ok(m)
        } else {
            Err(Problem::new(Kind::NoModel, format!("{} is not downloaded yet.", m.name)))
        };
    }
    let machine = Machine::detect();
    let mut fits: Vec<_> = catalog::for_machine(&machine).into_iter().filter(|(m, _)| ready(m)).collect();
    fits.sort_by_key(|(_, fit)| std::cmp::Reverse(*fit));
    fits.first().map(|(m, _)| *m).ok_or_else(|| Problem::new(Kind::NoModel, "No local model is downloaded yet."))
}

fn local(s: &Settings) -> Result<Box<dyn Chat>> {
    if s.local.engine == Engine::Server {
        return server(s);
    }
    let store = Store::default();
    let spec = local_choice(s, &store)?;
    let config = EngineConfig {
        threads: s.local.threads,
        context: s.local.context,
        gpu: s.local.gpu,
        ..Default::default()
    };
    let engine = LocalEngine::open(&store.path(spec), config).map_err(|e| {
        Problem::new(Kind::NoModel, format!("{} could not be opened ({e:#}). Remove and download it again.", spec.name))
    })?;
    Ok(Box::new(Local { engine, spec }))
}

fn server(s: &Settings) -> Result<Box<dyn Chat>> {
    let url = s.local.server_url.trim_end_matches('/');
    if !is_this_machine(url) {
        return Err(Problem::new(
            Kind::Other,
            format!("{url} is not on this machine, so it does not count as local AI."),
        ));
    }
    let models = completions::models(url, None)?;
    let model = match s.local.server_model.trim() {
        "" => models
            .first()
            .cloned()
            .ok_or_else(|| Problem::new(Kind::NoModel, "The local server has no model loaded."))?,
        m => m.to_owned(),
    };
    Ok(Box::new(Remote {
        name: format!("{model} (local server)"),
        connection: Arc::new(completions::Completions::new(url, None, &model, completions::Style::Server)),
        cloud: false,
        context: s.local.context,
    }))
}

/// Loopback addresses only, so that "local" keeps its meaning.
pub fn is_this_machine(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://")) else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.contains('@') {
        return false;
    }
    let name = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => host.rsplit_once(':').map_or(host, |(h, _)| h),
    };
    name == "localhost" || name.parse::<std::net::IpAddr>().is_ok_and(|a| a.is_loopback())
}

fn cloud(s: &Settings) -> Result<Box<dyn Chat>> {
    let p = s.cloud.provider;
    let key = match keys::find(p) {
        Ok(found) => found.map(|k| k.0),
        // A machine without a keychain can still have the sign-in of `ant auth login`.
        Err(_) if p == Provider::Claude => None,
        Err(e) => return Err(e),
    };
    let chat = connect_cloud(p, s.cloud.model(p), key, &p.info().url)?;
    Ok(Box::new(crate::meter::Metered { chat, path: crate::meter::path(), limit: s.limits.cloud_tokens_per_day }))
}

pub(crate) fn connect_cloud(p: Provider, model: &str, key: Option<Secret>, url: &str) -> Result<Box<dyn Chat>> {
    let connection: Arc<dyn Connection> = if p == Provider::Claude {
        // Claude also accepts the sign-in of `ant auth login`, so a key can be missing here.
        Arc::new(claude::Claude::new(key, model, url)?)
    } else {
        let info = p.info();
        let key = key.ok_or_else(|| Problem::new(Kind::NoKey, format!("There is no key for {}.", info.name)))?;
        match p {
            Provider::OpenAi => Arc::new(responses::Responses::new(url, key, model)),
            Provider::DeepSeek => {
                Arc::new(completions::Completions::new(url, Some(key), model, completions::Style::DeepSeek))
            }
            _ => Arc::new(completions::Completions::new(url, Some(key), model, completions::Style::OpenRouter)),
        }
    };
    let name = p.info().models.iter().find(|m| m.id == model).map_or(model, |m| &m.name);
    Ok(Box::new(Remote { connection, name: name.to_owned(), cloud: true, context: 200_000 }))
}

/// The model that the settings choose.
pub fn connect(s: &Settings) -> Result<Box<dyn Chat>> {
    match s.mode {
        Mode::Local => local(s),
        Mode::Cloud => cloud(s),
    }
}

/// The local model that answers while the cloud cannot be reached, if the settings allow it and one is ready.
pub fn stand_in(s: &Settings) -> Option<Box<dyn Chat>> {
    (s.mode == Mode::Cloud && s.cloud.local_when_offline).then(|| local(s).ok()).flatten()
}

/// Asks a provider whether it accepts a key, and whether the key can use the chosen model. Nothing is billed.
pub fn test_key(p: Provider, key: &Secret, model: &str) -> Result<()> {
    test_key_at(p, key, model, &p.info().url)
}

pub(crate) fn test_key_at(p: Provider, key: &Secret, model: &str, url: &str) -> Result<()> {
    let missing = || Problem::new(Kind::UnknownModel, format!("The key works, but it cannot use {model}."));
    match p {
        Provider::Claude => claude::Claude::new(Some(key.clone()), model, url)?
            .test()
            .map_err(|e| if e.kind == Kind::UnknownModel { missing() } else { e }),
        Provider::OpenRouter => {
            // The list of models is public there, so a wrong key would pass.
            crate::http::get(&format!("{url}/key"), Some(key))?;
            completions::models(url, Some(key))?.iter().any(|m| m == model).then_some(()).ok_or_else(missing)
        }
        _ => completions::models(url, Some(key))?.iter().any(|m| m == model).then_some(()).ok_or_else(missing),
    }
}

/// The models of a server on this machine.
pub fn server_models(url: &str) -> Result<Vec<String>> {
    if !is_this_machine(url) {
        return Err(Problem::new(
            Kind::Other,
            "The address must be on this machine, such as http://127.0.0.1:11434/v1.",
        ));
    }
    completions::models(url.trim_end_matches('/'), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_server_is_on_this_machine() {
        for url in ["http://127.0.0.1:11434/v1", "http://localhost:1234/v1", "http://[::1]:8080/v1", "http://127.0.0.1"]
        {
            assert!(is_this_machine(url), "{url}");
        }
        for url in [
            "http://example.com/v1",
            "http://127.0.0.1@example.com/v1",
            "http://localhost.example.com",
            "ftp://localhost",
            "http://192.168.1.4:80",
        ] {
            assert!(!is_this_machine(url), "{url}");
        }
    }
}
