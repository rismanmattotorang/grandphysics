//! Model files on disk: download with resume, verify, remove.

use crate::{Cancel, ModelSpec};
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Space to leave on the disk after a download.
const RESERVE: u64 = 1 << 30;

pub struct Store {
    dir: PathBuf,
    /// The address of Hugging Face, or of a mirror.
    host: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Missing,
    /// A stopped download, with the bytes that are here.
    Partial(u64),
    Ready,
}

/// The folder for the settings and files of GrandPhysics. `GP_HOME` overrides it.
pub fn home() -> PathBuf {
    if let Some(dir) = std::env::var_os("GP_HOME").filter(|d| !d.is_empty()) {
        return dir.into();
    }
    dirs::data_dir().unwrap_or_else(|| ".".into()).join("GrandPhysics").join("ai")
}

/// A client that trusts what the system trusts, so that it works behind a company's proxy.
pub fn http(timeout: Option<Duration>) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig};
    ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(timeout.unwrap_or(Duration::from_secs(60))))
        .build()
        .into()
}

impl Default for Store {
    fn default() -> Self {
        let host = std::env::var("HF_ENDPOINT").unwrap_or_else(|_| "https://huggingface.co".into());
        Self::new(home().join("models"), host)
    }
}

impl Store {
    pub fn new(dir: PathBuf, host: impl Into<String>) -> Self {
        Self { dir, host: host.into().trim_end_matches('/').to_owned() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn path(&self, m: &ModelSpec) -> PathBuf {
        self.dir.join(&m.file)
    }

    fn part(&self, m: &ModelSpec) -> PathBuf {
        self.dir.join(format!("{}.part", m.file))
    }

    pub fn state(&self, m: &ModelSpec) -> State {
        let size = |p: PathBuf| std::fs::metadata(p).map(|f| f.len()).ok();
        // A file gets its final name only after its checksum matched.
        if size(self.path(m)) == Some(m.bytes) {
            return State::Ready;
        }
        size(self.part(m)).filter(|n| *n > 0).map_or(State::Missing, State::Partial)
    }

    /// Downloads what is missing, checks the whole file, and gives it its name.
    /// A cancelled or broken download continues where it stopped.
    pub fn download(&self, m: &ModelSpec, cancel: &Cancel, mut progress: impl FnMut(u64)) -> Result<PathBuf> {
        let path = self.path(m);
        if self.state(m) == State::Ready {
            return Ok(path);
        }
        std::fs::create_dir_all(&self.dir).with_context(|| format!("creating {}", self.dir.display()))?;
        let part = self.part(m);
        // One handle for everything: on Windows the lock also keeps out other handles of this process.
        let mut file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&part)?;
        if file.try_lock().is_err() {
            bail!("another window is downloading {}", m.name);
        }
        let mut have = file.metadata()?.len();
        if have > m.bytes {
            file.set_len(0)?;
            have = 0;
        }
        if let Some(free) = free_space(&self.dir) {
            let need = m.bytes - have + RESERVE;
            ensure!(free >= need, "{} needs {} on the disk, and {} are free", m.name, size(need), size(free));
        }
        let mut hash = Sha256::new();
        let mut buf = vec![0u8; 1 << 18];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            ensure!(!cancel.is_cancelled(), "stopped");
        }
        progress(have);

        let url = format!("{}/{}/resolve/{}/{}", self.host, m.repo, m.revision, m.file);
        let agent = http(None);
        let mut failures = 0;
        while have < m.bytes {
            match self.fetch(&agent, &url, m, &mut file, &mut hash, &mut have, &mut buf, cancel, &mut progress) {
                Ok(()) => {}
                Err(e) if cancel.is_cancelled() => return Err(e.into()),
                Err(Broken::Final(e)) => return Err(e),
                Err(Broken::Retry(e)) => {
                    failures += 1;
                    if failures > 4 {
                        return Err(e.context("the connection broke again and again. What is here is kept"));
                    }
                    std::thread::sleep(Duration::from_secs(1 << failures));
                }
            }
        }
        file.sync_all()?;
        let got = format!("{:x}", hash.finalize());
        if got != m.sha256 {
            // Nothing in the file can be trusted, and continuing would fail again.
            std::fs::remove_file(&part)?;
            bail!("the file of {} did not match its checksum and was removed. Download it again", m.name);
        }
        std::fs::rename(&part, &path)?;
        Ok(path)
    }

    #[allow(clippy::too_many_arguments)]
    fn fetch(
        &self,
        agent: &ureq::Agent,
        url: &str,
        m: &ModelSpec,
        file: &mut File,
        hash: &mut Sha256,
        have: &mut u64,
        buf: &mut [u8],
        cancel: &Cancel,
        progress: &mut impl FnMut(u64),
    ) -> Result<(), Broken> {
        let retry = |e: anyhow::Error| Broken::Retry(e);
        let reply = agent
            .get(url)
            .header("Range", format!("bytes={have}-"))
            .call()
            .map_err(|e| retry(anyhow::Error::from(e).context("Hugging Face cannot be reached")))?;
        match reply.status().as_u16() {
            206 => {}
            // The server ignored the range and sends everything.
            200 if *have == 0 => {}
            200 => {
                file.set_len(0).and_then(|()| file.rewind()).map_err(|e| Broken::Final(e.into()))?;
                *hash = Sha256::new();
                *have = 0;
            }
            s @ (429 | 500..) => return Err(retry(anyhow::anyhow!("Hugging Face answered with status {s}"))),
            s => return Err(Broken::Final(anyhow::anyhow!("Hugging Face answered with status {s} for {}", m.name))),
        }
        let mut body = reply.into_body().into_reader();
        while *have < m.bytes {
            if cancel.is_cancelled() {
                return Err(Broken::Final(anyhow::anyhow!("stopped")));
            }
            let n = body.read(buf).map_err(|e| retry(e.into()))?;
            if n == 0 {
                return Err(retry(anyhow::anyhow!("the connection closed early")));
            }
            let n = n.min((m.bytes - *have) as usize);
            file.write_all(&buf[..n]).map_err(|e| Broken::Final(e.into()))?;
            hash.update(&buf[..n]);
            *have += n as u64;
            progress(*have);
        }
        Ok(())
    }

    /// Reads the whole file again and compares its checksum.
    pub fn verify(&self, m: &ModelSpec) -> Result<bool> {
        let mut file = File::open(self.path(m))?;
        let mut hash = Sha256::new();
        std::io::copy(&mut file, &mut hash)?;
        Ok(format!("{:x}", hash.finalize()) == m.sha256)
    }

    /// Deletes the file and any stopped download. Returns the bytes freed.
    pub fn remove(&self, m: &ModelSpec) -> Result<u64> {
        let mut freed = 0;
        for p in [self.path(m), self.part(m)] {
            if let Ok(meta) = std::fs::metadata(&p) {
                std::fs::remove_file(&p).with_context(|| format!("removing {}", p.display()))?;
                freed += meta.len();
            }
        }
        Ok(freed)
    }
}

enum Broken {
    Retry(anyhow::Error),
    Final(anyhow::Error),
}

impl From<Broken> for anyhow::Error {
    fn from(b: Broken) -> Self {
        match b {
            Broken::Retry(e) | Broken::Final(e) => e,
        }
    }
}

fn free_space(dir: &Path) -> Option<u64> {
    let dir = dir.canonicalize().ok()?;
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let on = disks.iter().filter(|d| dir.starts_with(d.mount_point()));
    on.max_by_key(|d| d.mount_point().as_os_str().len()).map(|d| d.available_space())
}

/// A number of bytes for people, such as `1.6 GB`.
pub fn size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1e9 { format!("{:.1} GB", b / 1e9) } else { format!("{:.0} MB", b / 1e6) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// Serves `data` on this machine. Each entry of `script` handles one request:
    /// how many bytes to send before the connection closes, and whether ranges are honored.
    fn serve(data: Vec<u8>, script: Vec<(usize, bool)>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let host = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(vec![]));
        let log = seen.clone();
        std::thread::spawn(move || {
            for (limit, ranges) in script {
                let (mut s, _) = listener.accept().unwrap();
                let mut from = 0;
                let mut lines = BufReader::new(s.try_clone().unwrap()).lines();
                while let Some(Ok(l)) = lines.next().filter(|l| l.as_ref().is_ok_and(|l| !l.is_empty())) {
                    if let Some(r) = l.to_ascii_lowercase().strip_prefix("range: bytes=") {
                        from = r.trim_end_matches('-').parse().unwrap();
                        log.lock().unwrap().push(r.to_owned());
                    }
                }
                let (code, body) = if ranges { ("206 Partial Content", &data[from..]) } else { ("200 OK", &data[..]) };
                let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(&body[..limit.min(body.len())]);
            }
        });
        (host, seen)
    }

    fn spec(data: &[u8]) -> ModelSpec {
        let mut m = crate::catalog::all()[0].clone();
        m.file = "m.gguf".into();
        m.bytes = data.len() as u64;
        m.sha256 = format!("{:x}", Sha256::digest(data));
        m
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gp-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn data() -> Vec<u8> {
        (0..900_000u32).map(|i| (i * 7 % 251) as u8).collect()
    }

    #[test]
    fn a_broken_download_continues_where_it_stopped() {
        let data = data();
        let (host, seen) = serve(data.clone(), vec![(300_000, true), (usize::MAX, true)]);
        let (store, m) = (Store::new(folder("resume"), host), spec(&data));
        let path = store.download(&m, &Cancel::default(), |_| {}).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), data);
        assert_eq!(*seen.lock().unwrap(), ["0-", "300000-"]);
        assert_eq!(store.state(&m), State::Ready);
        assert!(store.verify(&m).unwrap());
        assert_eq!(store.remove(&m).unwrap(), m.bytes);
        assert_eq!(store.state(&m), State::Missing);
    }

    #[test]
    fn a_server_without_ranges_starts_again() {
        let data = data();
        let (host, _) = serve(data.clone(), vec![(100_000, true), (usize::MAX, false)]);
        let (store, m) = (Store::new(folder("full"), host), spec(&data));
        let path = store.download(&m, &Cancel::default(), |_| {}).unwrap();
        assert_eq!(std::fs::read(path).unwrap(), data);
    }

    #[test]
    fn a_cancelled_download_is_kept_and_a_wrong_file_is_not() {
        let data = data();
        let (host, _) = serve(data.clone(), vec![(usize::MAX, true), (usize::MAX, true)]);
        let store = Store::new(folder("cancel"), host);
        let mut m = spec(&data);
        let cancel = Cancel::default();
        let stop = cancel.clone();
        assert!(
            store
                .download(&m, &cancel, |n| if n > 200_000 {
                    stop.cancel()
                })
                .is_err()
        );
        assert!(matches!(store.state(&m), State::Partial(n) if n > 200_000));
        m.sha256 = "0".repeat(64);
        let e = store.download(&m, &Cancel::default(), |_| {}).unwrap_err().to_string();
        assert!(e.contains("checksum"), "{e}");
        assert_eq!(store.state(&m), State::Missing);
    }
}
