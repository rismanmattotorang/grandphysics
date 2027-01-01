use crate::Author;
use anthropic::types::beta::messages as beta;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Claude,
    OpenAi,
    OpenRouter,
}

/// A provider with a chosen model.
pub struct Model {
    provider: Provider,
    name: String,
}

const MAX_TOKENS: i64 = 16_000;

impl Model {
    /// Claude has a default model. The others need a name, because model lists
    /// there change too often for a built-in default to stay right.
    pub fn new(provider: Provider, name: Option<String>) -> Result<Self> {
        let name = match (provider, name) {
            (_, Some(n)) => n,
            (Provider::Claude, None) => "claude-opus-5-6".into(),
            _ => bail!("choose a model with --model for this provider"),
        };
        Ok(Self { provider, name })
    }

    async fn claude(&self, system: &str, prompt: &str) -> Result<String> {
        let client = anthropic::Client::from_env()
            .context("no Claude credentials; run `ant auth login` or set ANTHROPIC_API_KEY")?;
        let params =
            beta::MessageCreateParams::new(self.name.as_str(), [beta::BetaMessageParam::user(prompt)], MAX_TOKENS)
                .system(system)
                .thinking(beta::BetaThinkingConfigAdaptive::new())
                .output_config(beta::BetaOutputConfig::new().effort(beta::BetaEffortLevel::Medium))
                // A declined request is retried on the provider's fallback model.
                .add_beta("server-side-fallback-2026-07-01")
                .fallbacks(beta::BetaFallbacksParam::Default);
        let message = client.beta().messages().create(params).await?;
        match message.stop_reason {
            Some(beta::BetaStopReason::Refusal) => bail!("the model declined this request"),
            Some(beta::BetaStopReason::MaxTokens) => bail!("the answer was cut off at {MAX_TOKENS} tokens"),
            _ => Ok(message.text()),
        }
    }

    fn chat_completions(&self, url: &str, key_var: &str, system: &str, prompt: &str) -> Result<String> {
        let key = std::env::var(key_var).with_context(|| format!("set {key_var} to use this provider"))?;
        let body = json!({
            "model": self.name,
            "messages": [{ "role": "system", "content": system }, { "role": "user", "content": prompt }],
        });
        let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
        let mut reply = agent.post(url).header("Authorization", format!("Bearer {key}")).send_json(&body)?;
        let status = reply.status();
        let answer: Value =
            reply.body_mut().read_json().with_context(|| format!("unreadable reply, status {status}"))?;
        ensure!(
            status.is_success(),
            "status {status}: {}",
            answer["error"]["message"].as_str().unwrap_or("no message")
        );
        completion_text(&answer)
    }
}

fn completion_text(answer: &Value) -> Result<String> {
    let choice = &answer["choices"][0];
    ensure!(choice["finish_reason"] != "length", "the answer was cut off");
    choice["message"]["content"].as_str().map(str::to_owned).context("the reply holds no text")
}

impl Author for Model {
    fn answer(&self, system: &str, prompt: &str) -> Result<String> {
        match self.provider {
            Provider::Claude => {
                let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
                rt.block_on(self.claude(system, prompt))
            }
            Provider::OpenAi => {
                self.chat_completions("https://api.openai.com/v1/chat/completions", "OPENAI_API_KEY", system, prompt)
            }
            Provider::OpenRouter => self.chat_completions(
                "https://openrouter.ai/api/v1/chat/completions",
                "OPENROUTER_API_KEY",
                system,
                prompt,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completions() {
        let ok = json!({"choices":[{"finish_reason":"stop","message":{"content":"hi"}}]});
        assert_eq!(completion_text(&ok).unwrap(), "hi");
        assert!(completion_text(&json!({"choices":[{"finish_reason":"length","message":{"content":"h"}}]})).is_err());
        assert!(completion_text(&json!({"choices":[]})).is_err());
    }

    #[test]
    fn only_claude_has_a_default_model() {
        assert!(Model::new(Provider::Claude, None).is_ok());
        assert!(Model::new(Provider::OpenRouter, None).is_err());
    }
}
