//! What can go wrong between a question and its answer, and what the user can do about it.

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// No local model is downloaded, or none fits.
    NoModel,
    NoKey,
    BadKey,
    NoCredit,
    /// The user's own limit in the settings.
    Limit,
    UnknownModel,
    Busy,
    Offline,
    TooLong,
    Declined,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub kind: Kind,
    pub message: String,
}

pub type Result<T> = std::result::Result<T, Problem>;

impl Problem {
    pub fn new(kind: Kind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }

    /// The next step for the user.
    pub fn advice(&self) -> &'static str {
        match self.kind {
            Kind::NoModel => "Download a local model in the AI settings, or choose cloud AI there.",
            Kind::NoKey => "Add a key in the AI settings, or choose local AI there.",
            Kind::BadKey => "Check the key in the AI settings. It may be revoked, or belong to another provider.",
            Kind::NoCredit => "Add credit to your account with the provider, or choose local AI.",
            Kind::Limit => "Raise the limit in the AI settings, or choose local AI, which has none.",
            Kind::UnknownModel => "Choose another model in the AI settings.",
            Kind::Busy => "Wait a minute and ask again.",
            Kind::Offline => "Check the connection, or choose local AI, which works without one.",
            Kind::TooLong => "Start a new conversation.",
            Kind::Declined => "Put the question in another way, or ask another model.",
            Kind::Other => "Ask again. If it happens again, try another model.",
        }
    }

    /// Whether a later attempt can work without a change by the user.
    pub fn is_passing(&self) -> bool {
        matches!(self.kind, Kind::Busy | Kind::Offline)
    }

    /// Reads the status and the message of a provider's error.
    pub(crate) fn from_status(status: u16, message: &str) -> Self {
        let low = message.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
        let kind = match status {
            401 | 403 => Kind::BadKey,
            402 => Kind::NoCredit,
            _ if has(&["insufficient_quota", "credit balance", "billing", "insufficient balance"]) => Kind::NoCredit,
            404 => Kind::UnknownModel,
            413 => Kind::TooLong,
            408 | 429 | 500..=599 => Kind::Busy,
            400 if has(&["context length", "context_length", "context window", "too long", "maximum context"]) => {
                Kind::TooLong
            }
            400 if has(&["model"]) && has(&["not found", "does not exist", "not a valid model", "invalid model"]) => {
                Kind::UnknownModel
            }
            _ => Kind::Other,
        };
        let message = if message.is_empty() { "no message" } else { message };
        Self::new(kind, format!("The provider answered: {} (status {status}).", message.trim_end_matches('.')))
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.message, self.advice())
    }
}

impl std::error::Error for Problem {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_sorted_by_what_helps() {
        for (status, message, kind) in [
            (401, "invalid x-api-key", Kind::BadKey),
            (400, "Your credit balance is too low", Kind::NoCredit),
            (429, "You exceeded your current quota: insufficient_quota", Kind::NoCredit),
            (429, "Rate limit reached", Kind::Busy),
            (529, "Overloaded", Kind::Busy),
            (400, "This model's maximum context length is 1000 tokens", Kind::TooLong),
            (400, "foo/bar is not a valid model ID", Kind::UnknownModel),
            (400, "bad field", Kind::Other),
        ] {
            assert_eq!(Problem::from_status(status, message).kind, kind, "{message}");
        }
    }
}
