use serde::{Deserialize, Serialize};

use super::link::RepositoryLink;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Request {
    /// Reads the window showing `repo`, or without it the most recently active repository window.
    Selection { repo: Option<String> },
    /// Opens or activates the window for `repo`, or takes the most recently active one, then applies each given step in order.
    Navigate {
        repo: Option<String>,
        revset: Option<String>,
        change: Option<String>,
        file: Option<String>,
    },
    /// Opens the link's repository and follows its revset, change and file; a step that cannot be followed shows as the window's error.
    Follow(RepositoryLink),
    /// Opens the Overview window of `repo` and reloads one already open, narrows its lanes to `filter`, and selects the lane holding `change`.
    Overview {
        repo: String,
        filter: String,
        change: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Window(WindowState),
    /// The ID of the lane the Overview window selected, if it shows one.
    Lane(Option<String>),
    Closed,
    Error(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowState {
    pub path: String,
    pub revset: String,
    pub selected_change_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notice: Option<String>,
    /// Unix milliseconds of the window's last activation, which orders windows across app processes.
    pub activated_at: u64,
    /// Whether the app opens repositories as tabs; an app older than the setting leaves it out.
    #[serde(default)]
    pub tabs: bool,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Hello {
    pub(super) nonce: String,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Challenge {
    pub(super) proof: String,
    pub(super) nonce: String,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Envelope {
    pub(super) proof: String,
    pub(super) request: Request,
}
