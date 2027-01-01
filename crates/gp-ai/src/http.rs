//! Requests to providers that have no Rust library of their own.

use crate::keys::Secret;
use crate::problem::{Kind, Problem, Result};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::sync::OnceLock;
use std::time::Duration;

/// Waits before the second and the third attempt.
const WAITS: [u64; 2] = [1, 4];

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .http_status_as_error(false)
            .user_agent("GrandPhysics")
            .timeout_connect(Some(Duration::from_secs(15)))
            // A strong model can think for minutes before its first word.
            .timeout_recv_response(Some(Duration::from_secs(600)))
            .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
            .build()
            .into()
    })
}

fn offline(url: &str, e: &ureq::Error) -> Problem {
    let host = url.split('/').nth(2).unwrap_or(url);
    Problem::new(Kind::Offline, format!("{host} cannot be reached ({e})."))
}

/// Sends a request, with a second and a third attempt when the failure can pass.
fn attempt(
    url: &str,
    key: Option<&Secret>,
    once: impl Fn(Option<String>) -> std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<ureq::Body> {
    let mut waits = WAITS.iter();
    loop {
        let (problem, wait) = match once(key.map(|k| format!("Bearer {}", k.reveal()))) {
            Ok(reply) if reply.status().is_success() => return Ok(reply.into_body()),
            Ok(mut reply) => {
                let wait = reply.headers().get("retry-after").and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
                let body = reply.body_mut().with_config().limit(1 << 20).read_to_string().unwrap_or_default();
                let message = error_message(&body);
                let message = key.map_or(message.clone(), |k| k.redact(&message));
                (Problem::from_status(reply.status().as_u16(), &message), wait)
            }
            Err(e) => (offline(url, &e), None),
        };
        match waits.next() {
            Some(w) if problem.is_passing() && wait.unwrap_or(0) <= 30 => {
                std::thread::sleep(Duration::from_secs(if cfg!(test) { 0 } else { wait.unwrap_or(*w) }));
            }
            _ => return Err(problem),
        }
    }
}

/// The message in an error body, which every provider words a little differently.
pub(crate) fn error_message(body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    let e = &v["error"];
    let text = e["message"].as_str().or(e.as_str()).or(v["message"].as_str()).unwrap_or("");
    let code = e["code"].as_str().filter(|c| !text.contains(c)).map(|c| format!(" ({c})")).unwrap_or_default();
    format!("{}{code}", text.chars().take(400).collect::<String>())
}

pub(crate) fn get(url: &str, key: Option<&Secret>) -> Result<Value> {
    let mut body = attempt(url, key, |auth| {
        let r = agent().get(url).config().timeout_global(Some(Duration::from_secs(30))).build();
        auth.into_iter().fold(r, |r, a| r.header("Authorization", a)).call()
    })?;
    body.read_json().map_err(|e| Problem::new(Kind::Other, format!("The answer could not be read ({e}).")))
}

/// Posts a request and hands each event of the answer to `on` until `on` returns false.
pub(crate) fn stream(
    url: &str,
    key: Option<&Secret>,
    request: &Value,
    mut on: impl FnMut(Value) -> Result<bool>,
) -> Result<()> {
    let body = attempt(url, key, |auth| {
        auth.into_iter().fold(agent().post(url), |r, a| r.header("Authorization", a)).send_json(request)
    })?;
    for line in BufReader::new(body.into_reader()).lines() {
        let line = line.map_err(|e| Problem::new(Kind::Offline, format!("The connection broke off ({e}).")))?;
        let Some(data) = line.strip_prefix("data:").map(str::trim) else { continue };
        if data == "[DONE]" {
            break;
        }
        let event = serde_json::from_str(data)
            .map_err(|e| Problem::new(Kind::Other, format!("A part of the answer could not be read ({e}).")))?;
        if !on(event)? {
            break;
        }
    }
    Ok(())
}
