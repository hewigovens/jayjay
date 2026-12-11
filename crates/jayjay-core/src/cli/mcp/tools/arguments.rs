use serde::Deserialize;

use crate::NoteSide;

fn trunk() -> String {
    "trunk()".to_owned()
}

fn working_copy() -> String {
    "@".to_owned()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RepoArg {
    pub(super) repo: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReviewStatusArgs {
    pub(super) repo: String,
    #[serde(default = "working_copy")]
    pub(super) revision: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReviewNotesArgs {
    pub(super) repo: String,
    #[serde(default = "working_copy")]
    pub(super) revision: String,
    #[serde(default)]
    pub(super) include_resolved: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum SideArg {
    #[default]
    New,
    Old,
}

impl From<SideArg> for NoteSide {
    fn from(side: SideArg) -> Self {
        match side {
            SideArg::New => NoteSide::New,
            SideArg::Old => NoteSide::Old,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReviewAddNoteArgs {
    pub(super) repo: String,
    #[serde(default = "working_copy")]
    pub(super) revision: String,
    pub(super) file: String,
    pub(super) line: u32,
    #[serde(default)]
    pub(super) side: SideArg,
    pub(super) message: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReviewResolveNoteArgs {
    pub(super) repo: String,
    #[serde(default = "working_copy")]
    pub(super) revision: String,
    pub(super) id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReviewMarkArgs {
    pub(super) repo: String,
    #[serde(default = "working_copy")]
    pub(super) revision: String,
    pub(super) file: String,
    pub(super) expected_commit: String,
    pub(super) line: Option<u32>,
    #[serde(default)]
    pub(super) side: SideArg,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReviewUnmarkArgs {
    pub(super) repo: String,
    #[serde(default = "working_copy")]
    pub(super) revision: String,
    pub(super) file: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WorkspaceAddArgs {
    pub(super) repo: String,
    pub(super) name: String,
    #[serde(default = "trunk")]
    pub(super) revision: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WorkspacePruneArgs {
    pub(super) repo: String,
    #[serde(default)]
    pub(super) names: Vec<String>,
    #[serde(default)]
    pub(super) all: bool,
}

#[cfg(target_os = "macos")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AppOpenRepoArgs {
    pub(super) path: String,
    pub(super) revset: Option<String>,
    pub(super) change: Option<String>,
    pub(super) file: Option<String>,
}

#[cfg(target_os = "macos")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AppSelectChangeArgs {
    pub(super) change: String,
    pub(super) repo: Option<String>,
    pub(super) revset: Option<String>,
}

#[cfg(target_os = "macos")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AppShowFileArgs {
    pub(super) file: String,
    pub(super) repo: Option<String>,
}

#[cfg(target_os = "macos")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AppShowOverviewArgs {
    pub(super) repo: String,
    #[serde(default)]
    pub(super) filter: String,
    pub(super) change: Option<String>,
}

#[cfg(target_os = "macos")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OptionalRepoArg {
    pub(super) repo: Option<String>,
}
