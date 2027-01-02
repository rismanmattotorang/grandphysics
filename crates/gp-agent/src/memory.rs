//! What the assistant keeps on this machine: conversations, and a short file about the learner.
//! Both are plain files that the learner can read, change and delete.

use gp_local::{Message, Role};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// One question with its answer, as the learner saw them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Turn {
    pub ask: String,
    pub answer: String,
}

/// A question of a scene that waits for the learner's choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quiz {
    pub scene: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub cwd: PathBuf,
    /// Seconds since 1970.
    pub updated: u64,
    pub turns: Vec<Turn>,
    /// What the model reads, without the system text.
    pub messages: Vec<Message>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiz: Option<Quiz>,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `2027-01-31T08:00:00Z`.
pub fn date(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    // Civil date from days, after Howard Hinnant.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    let s = seconds % 86_400;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

impl Conversation {
    pub fn new(id: String, cwd: PathBuf) -> Self {
        Self { id, cwd, updated: now(), ..Default::default() }
    }

    pub fn title(&self) -> String {
        let first = self.turns.first().map_or("", |t| t.ask.lines().next().unwrap_or(""));
        crate::tools::clip(first, 60)
    }
}

/// The folder of conversations.
pub struct Archive(pub PathBuf);

impl Archive {
    /// An id comes from the other side of a protocol, so it must not name another folder.
    fn path(&self, id: &str) -> Option<PathBuf> {
        let fine = !id.is_empty() && id.len() < 80 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
        fine.then(|| self.0.join(format!("{id}.json")))
    }

    pub fn save(&self, c: &Conversation) -> std::io::Result<()> {
        let Some(path) = self.path(&c.id) else { return Ok(()) };
        std::fs::create_dir_all(&self.0)?;
        let new = path.with_extension("new");
        std::fs::write(&new, serde_json::to_string(c)?)?;
        std::fs::rename(new, path)
    }

    pub fn load(&self, id: &str) -> Option<Conversation> {
        serde_json::from_str(&std::fs::read_to_string(self.path(id)?).ok()?).ok()
    }

    pub fn delete(&self, id: &str) {
        if let Some(p) = self.path(id) {
            let _ = std::fs::remove_file(p);
        }
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Conversation> {
        let files = std::fs::read_dir(&self.0).into_iter().flatten().flatten().map(|e| e.path());
        let mut all: Vec<Conversation> = files
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .filter_map(|p| serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok())
            .collect();
        all.sort_by_key(|c| std::cmp::Reverse(c.updated));
        all
    }

    /// Deletes every conversation and returns how many there were.
    pub fn clear(&self) -> usize {
        let all = self.list();
        all.iter().for_each(|c| self.delete(&c.id));
        all.len()
    }
}

const HEAD: &str = "# What the assistant remembers about you\n\n\
The assistant reads this file before it answers. Change or delete anything. Settings > AI Assistant turns it off.\n";
const MAX_NOTES: usize = 40;

/// What is known about the learner, kept as Markdown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Learner {
    pub notes: Vec<String>,
    /// For each topic, how often it was asked about.
    pub topics: BTreeMap<String, u32>,
    /// For each scene, whether its question was answered right the last time.
    pub quizzes: BTreeMap<String, bool>,
}

impl Learner {
    pub fn path() -> PathBuf {
        gp_local::store::home().join("learner.md")
    }

    pub fn load(path: &Path) -> Self {
        let mut l = Self::default();
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let mut part = "";
        for line in text.lines() {
            if let Some(h) = line.strip_prefix("## ") {
                part = h.trim();
                continue;
            }
            let Some(item) = line.trim().strip_prefix("- ").map(str::trim) else { continue };
            let pair = item.rsplit_once(": ");
            match (part, pair) {
                ("Topics", Some((k, v))) => {
                    l.topics.insert(k.into(), v.trim_end_matches('×').parse().unwrap_or(1));
                }
                ("Questions of simulations", Some((k, v))) => {
                    l.quizzes.insert(k.into(), v == "right");
                }
                ("Topics" | "Questions of simulations", None) => {}
                _ => l.notes.push(item.into()),
            }
        }
        l
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut s = HEAD.to_owned();
        let _ = write!(s, "\n## Notes\n\n");
        self.notes.iter().for_each(|n| s.push_str(&format!("- {n}\n")));
        let _ = write!(s, "\n## Topics\n\n");
        self.topics.iter().for_each(|(k, n)| s.push_str(&format!("- {k}: {n}×\n")));
        let _ = write!(s, "\n## Questions of simulations\n\n");
        self.quizzes.iter().for_each(|(k, r)| s.push_str(&format!("- {k}: {}\n", if *r { "right" } else { "wrong" })));
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, s)
    }

    pub fn note(&mut self, text: &str) {
        let text = crate::tools::clip(&text.split_whitespace().collect::<Vec<_>>().join(" "), 200);
        if !text.is_empty() && !self.notes.contains(&text) {
            self.notes.push(text);
            if self.notes.len() > MAX_NOTES {
                self.notes.remove(0);
            }
        }
    }

    /// The few lines that matter for a question about `topics`.
    pub fn brief(&self, topics: &[String]) -> String {
        let mut s = String::new();
        for n in self.notes.iter().rev().take(6) {
            let _ = writeln!(s, "- {n}");
        }
        for t in topics.iter().filter_map(|t| self.topics.get_key_value(t)).filter(|(_, n)| **n > 1).take(2) {
            let _ = writeln!(s, "- asked about {} {} times before", t.0, t.1);
        }
        s
    }
}

/// A careful estimate. Formulas and Lean take more tokens than prose.
pub fn tokens(text: &str) -> usize {
    text.chars().count() / 3 + 4
}

fn size(m: &[Message]) -> usize {
    m.iter().map(|m| tokens(&m.text) + m.calls.iter().map(|c| tokens(&c.args.to_string()) + 12).sum::<usize>()).sum()
}

/// Makes a conversation fit: old tool results go first, then old turns shrink to one line each,
/// and last the results of the current question are cut. Returns whether anything changed.
pub fn fit(messages: &mut Vec<Message>, budget: usize) -> bool {
    if size(messages) <= budget {
        return false;
    }
    // A provider's own form of a message is valid only in an unchanged conversation.
    for m in messages.iter_mut() {
        m.raw = None;
    }
    let current = messages.iter().rposition(|m| m.role == Role::User).unwrap_or(0);
    for m in &mut messages[..current] {
        m.reasoning.clear();
        if m.role == Role::Tool && m.text.len() > 120 {
            m.text = "(This result was removed to save space. Call the tool again if it matters.)".into();
        }
    }
    if size(messages) > budget && current > 0 {
        let mut kept = messages.split_off(current);
        let mut digest = String::from("Earlier in this conversation:\n");
        for m in messages.iter().filter(|m| !m.text.is_empty()) {
            match m.role {
                Role::User => {
                    let ask = m.text.rsplit("Question: ").next().unwrap_or(&m.text);
                    // A digest of a digest keeps its lines.
                    let old =
                        m.text.strip_prefix("Earlier in this conversation:\n").and_then(|t| t.split("\n\n").next());
                    if let Some(old) = old {
                        let _ = writeln!(digest, "{old}");
                    }
                    let _ = writeln!(digest, "- The learner asked: {}", crate::tools::clip(ask, 160));
                }
                Role::Assistant if m.calls.is_empty() => {
                    let _ = writeln!(digest, "  You answered: {}", crate::tools::clip(&m.text.replace('\n', " "), 240));
                }
                _ => {}
            }
        }
        // The newest lines matter most.
        let most = budget / 4 * 3;
        if digest.len() > most {
            let from = (digest.len() - most..).find(|i| digest.is_char_boundary(*i)).unwrap_or(0);
            digest =
                format!("Earlier in this conversation:\n{}", digest[from..].split_once('\n').map_or("", |(_, r)| r));
        }
        kept[0].text = format!("{}\n\n{}", digest.trim_end(), kept[0].text);
        *messages = kept;
    }
    for most in [1500, 400] {
        if size(messages) > budget {
            for m in messages.iter_mut().filter(|m| m.role == Role::Tool) {
                m.text = crate::tools::clip(&m.text, most);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use gp_local::ToolCall;
    use serde_json::json;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gp-agent-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn dates() {
        assert_eq!(date(0), "1970-01-01T00:00:00Z");
        assert_eq!(date(1_798_761_600), "2027-01-01T00:00:00Z");
        assert_eq!(date(1_709_208_000), "2024-02-29T12:00:00Z");
    }

    #[test]
    fn the_learner_file_can_be_edited_by_hand() {
        let path = folder("learner").join("learner.md");
        let mut l = Learner::default();
        l.note("prepares  for an exam\non waves");
        l.note("prepares for an exam on waves");
        l.topics.insert("Pendulum".into(), 3);
        l.quizzes.insert("wave".into(), false);
        l.save(&path).unwrap();
        assert_eq!(Learner::load(&path), l);
        let text = std::fs::read_to_string(&path).unwrap().replace("- Pendulum: 3×\n", "") + "stray text\n";
        std::fs::write(&path, text).unwrap();
        let l = Learner::load(&path);
        assert!(l.topics.is_empty() && l.notes == ["prepares for an exam on waves"]);
        assert!(Learner::load(Path::new("/nowhere")).notes.is_empty());
    }

    #[test]
    fn conversations_stay_inside_their_folder() {
        let a = Archive(folder("chats"));
        let mut c = Conversation::new("abc-1".into(), "/p".into());
        c.turns.push(Turn { ask: "Why?".into(), answer: "Because.".into() });
        a.save(&c).unwrap();
        a.save(&Conversation::new("../evil".into(), "/p".into())).unwrap();
        assert!(a.load("../evil").is_none());
        assert_eq!(a.list().iter().map(Conversation::title).collect::<Vec<_>>(), ["Why?"]);
        assert_eq!(a.clear(), 1);
        assert!(a.list().is_empty());
    }

    #[test]
    fn a_long_conversation_keeps_its_last_question_and_an_outline() {
        let call = ToolCall { id: "1".into(), name: "x".into(), args: json!({}) };
        let mut m = vec![];
        for i in 0..8 {
            m.push(Message::user(format!("Notes\n\nQuestion: number {i}?")));
            let mut a = Message::assistant("");
            a.calls.push(call.clone());
            a.raw = Some(json!(1));
            m.push(a);
            m.push(Message::tool(&call, "r".repeat(3000)));
            m.push(Message::assistant(format!("Answer {i}. {}", "a".repeat(500))));
        }
        m.push(Message::user("Question: last?"));
        assert!(!fit(&mut m.clone(), 100_000));
        let mut some = m.clone();
        assert!(fit(&mut some, 4000));
        assert_eq!(some.len(), m.len(), "only results went");
        assert!(fit(&mut m, 700));
        assert!(size(&m) <= 700, "{}", size(&m));
        assert_eq!(m.len(), 1);
        assert!(m[0].text.contains("number 7?") && m[0].text.ends_with("Question: last?"));
    }
}
