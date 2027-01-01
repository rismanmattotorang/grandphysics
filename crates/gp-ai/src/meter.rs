//! Counts the cloud tokens of a day, so that a limit can hold.

use crate::chat::Chat;
use crate::problem::{Kind, Problem, Result};
use gp_local::{Cancel, ChatRequest, Delta, Reply, store};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Day {
    /// Days since 1970, in UTC.
    day: u64,
    pub tokens: u64,
}

pub fn path() -> PathBuf {
    store::home().join("usage.json")
}

/// What was used today.
pub fn today(path: &Path) -> Day {
    let day = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400);
    let saved = std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<Day>(&b).ok());
    saved.filter(|d| d.day == day).unwrap_or(Day { day, tokens: 0 })
}

fn add(path: &Path, tokens: u64) {
    let mut d = today(path);
    d.tokens += tokens;
    // A count that cannot be written must not lose the answer that was paid for.
    let _ = path.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(path, serde_json::to_vec(&d).unwrap_or_default());
}

pub(crate) struct Metered {
    pub chat: Box<dyn Chat>,
    pub path: PathBuf,
    /// 0 sets no limit.
    pub limit: u64,
}

impl Chat for Metered {
    fn chat(&self, req: &ChatRequest, cancel: &Cancel, on: &mut dyn FnMut(Delta)) -> Result<Reply> {
        if self.limit > 0 && today(&self.path).tokens >= self.limit {
            let text = format!("Your limit of {} cloud tokens for today is reached.", self.limit);
            return Err(Problem::new(Kind::Limit, text));
        }
        let r = self.chat.chat(req, cancel, on)?;
        add(&self.path, r.usage.input + r.usage.output);
        Ok(r)
    }
    fn name(&self) -> String {
        self.chat.name()
    }
    fn is_cloud(&self) -> bool {
        self.chat.is_cloud()
    }
    fn is_small(&self) -> bool {
        self.chat.is_small()
    }
    fn uses_tools(&self) -> bool {
        self.chat.uses_tools()
    }
    fn context(&self) -> usize {
        self.chat.context()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gp_local::{Message, Stop, Usage};

    struct Fixed;
    impl Chat for Fixed {
        fn chat(&self, _: &ChatRequest, _: &Cancel, _: &mut dyn FnMut(Delta)) -> Result<Reply> {
            let usage = Usage { input: 60, output: 10, ..Default::default() };
            Ok(Reply { message: Message::assistant("x"), stop: Stop::Done, usage })
        }
        fn name(&self) -> String {
            "fixed".into()
        }
    }

    #[test]
    fn the_daily_limit_holds_and_ends_with_the_day() {
        let path = std::env::temp_dir().join(format!("gp-usage-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let m = Metered { chat: Box::new(Fixed), path: path.clone(), limit: 100 };
        let ask = || m.chat(&ChatRequest::default(), &Cancel::default(), &mut |_| {});
        assert!(ask().is_ok() && ask().is_ok());
        assert_eq!((today(&path).tokens, ask().unwrap_err().kind), (140, Kind::Limit));
        std::fs::write(&path, r#"{"day": 1, "tokens": 140}"#).unwrap();
        assert!(ask().is_ok());
    }
}
