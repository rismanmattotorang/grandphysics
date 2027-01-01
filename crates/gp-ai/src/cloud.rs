//! The cloud providers, each with the few models that lead in mathematics and science.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Claude,
    OpenAi,
    OpenRouter,
    DeepSeek,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProviderInfo {
    pub id: Provider,
    pub name: String,
    pub maker: String,
    /// A key in this environment variable is used before the one in the keychain.
    pub key_var: String,
    pub url: String,
    /// Where a user creates a key.
    pub key_page: String,
    pub models_page: String,
    /// What a user should know before they send anything.
    pub note: String,
    /// The first one is the default.
    pub models: Vec<CloudModel>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CloudModel {
    pub id: String,
    pub name: String,
    pub about: String,
}

pub fn providers() -> &'static [ProviderInfo] {
    static ALL: OnceLock<Vec<ProviderInfo>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../cloud.json")).expect("cloud.json is tested"))
}

impl Provider {
    pub const ALL: [Self; 4] = [Self::Claude, Self::OpenAi, Self::OpenRouter, Self::DeepSeek];

    pub fn info(self) -> &'static ProviderInfo {
        providers().iter().find(|p| p.id == self).expect("cloud.json has every provider")
    }

    /// The name in commands and in the keychain.
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenAi => "openai",
            Self::OpenRouter => "openrouter",
            Self::DeepSeek => "deepseek",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_provider_is_described() {
        for p in Provider::ALL {
            let i = p.info();
            assert_eq!(serde_json::to_value(p).unwrap(), p.id());
            assert!(!i.models.is_empty() && i.url.starts_with("https://") && !i.url.ends_with('/'));
            assert!(i.key_page.starts_with("https://") && i.key_var.ends_with("_API_KEY"));
        }
    }
}
