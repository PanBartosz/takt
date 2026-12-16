//! Carry the launcher's locale over IPC. The sandbox uses C.UTF-8.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    English,
    Polish,
}

impl Language {
    pub fn current() -> Self {
        let locale = ["TAKT_LANG", "LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|k| std::env::var(k).ok())
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        if locale.split(['_', '-', '.']).next() == Some("pl") {
            Self::Polish
        } else {
            Self::English
        }
    }
    pub fn pick(self, english: &'static str, polish: &'static str) -> &'static str {
        match self {
            Self::Polish => polish,
            Self::English => english,
        }
    }
}
