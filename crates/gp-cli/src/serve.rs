use anyhow::{Result, anyhow, ensure};
use std::path::{Component, Path, PathBuf};
use tiny_http::{Header, Method, Request, Response, Server};

fn mime(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript",
        "css" => "text/css",
        "json" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

/// Maps a request path into `web`, refusing anything that could leave it.
fn resolve(web: &Path, url: &str) -> Option<PathBuf> {
    let path = url.split(['?', '#']).next()?.trim_start_matches('/');
    let path = Path::new(if path.is_empty() { "index.html" } else { path });
    path.components().all(|c| matches!(c, Component::Normal(_))).then(|| web.join(path))
}

/// Only answers pages that were opened under a loopback name, so a website
/// cannot reach the server by pointing its own domain at this machine.
fn local_host(request: &Request) -> bool {
    let host = request.headers().iter().find(|h| h.field.equiv("Host")).map(|h| h.value.as_str());
    host.is_some_and(|h| matches!(h.rsplit_once(':').map_or(h, |(name, _)| name), "127.0.0.1" | "localhost"))
}

pub fn run(web: &Path, scene: Option<PathBuf>, port: u16) -> Result<()> {
    ensure!(
        web.join("index.html").exists(),
        "{} holds no player; build it with `npm run build` in web/",
        web.display()
    );
    let server = Server::http(("127.0.0.1", port)).map_err(|e| anyhow!("port {port}: {e}"))?;
    println!("GrandPhysics player at http://127.0.0.1:{port}/{}", if scene.is_some() { "#live" } else { "" });
    for request in server.incoming_requests() {
        let file = match request.url() {
            "/live.gpscene.json" => scene.clone(),
            url => resolve(web, url),
        };
        let header = |k: &str, v: &str| Header::from_bytes(k, v).expect("static header");
        let sent = if !local_host(&request) || *request.method() != Method::Get {
            request.respond(Response::empty(403))
        } else if let Some((path, bytes)) = file.and_then(|p| std::fs::read(&p).ok().map(|b| (p, b))) {
            request.respond(
                Response::from_data(bytes)
                    .with_header(header("Content-Type", mime(&path)))
                    .with_header(header("Cache-Control", "no-cache"))
                    .with_header(header("X-Content-Type-Options", "nosniff")),
            )
        } else {
            request.respond(Response::empty(404))
        };
        if let Err(e) = sent {
            eprintln!("connection closed early: {e}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_inside_the_player() {
        let web = Path::new("/w");
        assert_eq!(resolve(web, "/"), Some("/w/index.html".into()));
        assert_eq!(resolve(web, "/a/b.js?v=1"), Some("/w/a/b.js".into()));
        for bad in ["/../x", "/a/../../x", "//etc/../x"] {
            assert_eq!(resolve(web, bad), None, "{bad}");
        }
    }
}
