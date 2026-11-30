//! Draft a commit message / PR text from a diff with the user's own `claude -p`. Port of `src/drover/git_ai/`.

pub mod diff_pack;
pub mod pr_feedback;
pub mod prompts;
pub mod runner;

/// Why a draft (or a PR feedback read) failed. `kind`: no_claude | busy | timeout | cancelled | failed | empty | nothing | no_gh | no_pr.
#[derive(Debug, Clone, PartialEq)]
pub struct DraftError {
    pub kind: &'static str,
    pub message: String,
}

impl DraftError {
    pub fn new(kind: &'static str, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }
}
