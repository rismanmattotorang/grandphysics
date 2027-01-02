//! The choices of the user, in one file without secrets: `ai.json`.

use crate::cloud::Provider;
use gp_local::{Thinking, catalog, store};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Local,
    Cloud,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Engine {
    /// Smiley Core, inside GrandPhysics.
    #[default]
    BuiltIn,
    /// A program on this machine with an OpenAI-compatible address: Ollama, LM Studio, llama.cpp.
    Server,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mode: Mode,
    pub thinking: Thinking,
    pub local: Local,
    pub cloud: Cloud,
    pub limits: Limits,
    pub privacy: Privacy,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Local {
    /// An id of the list. Without it, the best model that is downloaded and fits.
    pub model: Option<String>,
    pub engine: Engine,
    pub server_url: String,
    /// Empty takes the first model that the server lists.
    pub server_model: String,
    /// 0 uses every physical core.
    pub threads: usize,
    /// Tokens that one conversation can hold.
    pub context: usize,
    /// Lets a graphics processor read prompts when it is faster than the processor. Off until it was measured on one.
    pub gpu: bool,
}

impl Default for Local {
    fn default() -> Self {
        Self {
            model: None,
            engine: Engine::BuiltIn,
            server_url: "http://127.0.0.1:11434/v1".into(),
            server_model: String::new(),
            threads: 0,
            context: catalog::CONTEXT,
            gpu: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cloud {
    pub provider: Provider,
    /// The chosen model of each provider. Without one, its default.
    pub models: BTreeMap<Provider, String>,
    /// Answer with a local model when the provider cannot be reached.
    pub local_when_offline: bool,
}

impl Default for Cloud {
    fn default() -> Self {
        Self { provider: Provider::Claude, models: BTreeMap::new(), local_when_offline: true }
    }
}

impl Cloud {
    pub fn model(&self, p: Provider) -> &str {
        self.models.get(&p).unwrap_or(&p.info().models[0].id)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    /// How often the assistant may use tools for one question.
    pub steps: usize,
    /// The longest answer, in tokens.
    pub answer_tokens: usize,
    /// Cloud tokens per day, read and written. 0 sets no limit.
    pub cloud_tokens_per_day: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self { steps: 8, answer_tokens: 2048, cloud_tokens_per_day: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Privacy {
    /// Keep conversations on this machine.
    pub keep_history: bool,
    /// Remember the learner's progress on this machine.
    pub remember: bool,
}

impl Default for Privacy {
    fn default() -> Self {
        Self { keep_history: true, remember: true }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        store::home().join("ai.json")
    }

    /// Never fails. A file that cannot be read is kept under another name, and the
    /// second value says so.
    pub fn load(path: &Path) -> (Self, Option<String>) {
        let Ok(text) = std::fs::read_to_string(path) else { return Default::default() };
        match serde_json::from_str::<Self>(&text) {
            Ok(s) => (s.cleaned(), None),
            Err(e) => {
                let kept = path.with_extension("json.broken");
                let _ = std::fs::rename(path, &kept);
                let note = format!(
                    "The AI settings could not be read ({e}), so the defaults are in use. The old file is {}.",
                    kept.display()
                );
                (Self::default(), Some(note))
            }
        }
    }

    /// Replaces the file in one step, so that a crash cannot leave half of it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let new = path.with_extension(format!("json.{}", std::process::id()));
        std::fs::write(&new, serde_json::to_string_pretty(self)? + "\n")?;
        std::fs::rename(new, path)
    }

    /// Brings numbers that were edited by hand into their ranges.
    pub fn cleaned(mut self) -> Self {
        self.local.context = self.local.context.clamp(2048, 32_768);
        self.local.threads = self.local.threads.min(256);
        self.local.model = self.local.model.filter(|m| catalog::find(m).is_some());
        self.limits.steps = self.limits.steps.clamp(1, 50);
        self.limits.answer_tokens = self.limits.answer_tokens.clamp(256, 16_384);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("gp-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn local_ai_is_the_default_and_choices_survive() {
        let file = dir("keep").join("ai.json");
        assert_eq!(Settings::load(&file), (Settings::default(), None));
        let mut s = Settings::default();
        assert_eq!((s.mode, s.cloud.model(Provider::Claude)), (Mode::Local, "claude-opus-5-6"));
        s.mode = Mode::Cloud;
        s.cloud.models.insert(Provider::DeepSeek, "deepseek-flash".into());
        s.save(&file).unwrap();
        assert_eq!(Settings::load(&file), (s, None));
    }

    #[test]
    fn a_broken_or_edited_file_does_no_harm() {
        let file = dir("broken").join("ai.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, r#"{"mode": "cloud", "limits": {"steps": 9999}, "future": 1}"#).unwrap();
        let (s, note) = Settings::load(&file);
        assert_eq!((s.mode, s.limits.steps, note), (Mode::Cloud, 50, None));
        std::fs::write(&file, "{").unwrap();
        let (s, note) = Settings::load(&file);
        assert!(s == Settings::default() && note.is_some() && file.with_extension("json.broken").exists());
    }
}
