#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConflictEditorData {
    pub path: String,
    /// Whether the editor was opened for this workspace's working-copy commit.
    pub is_working_copy: bool,
    /// Snapshot-stable, unlike a commit id, so an open editor survives working-copy snapshots.
    pub change_id: String,
    /// Fingerprint of the conflict's file ids at load; a mismatch at save means the sides changed underneath.
    pub conflict_id: String,
    /// The parent's selection id: its commit id when its change id is ambiguous.
    pub inherited_from: Option<crate::ShortId>,
    pub left: ConflictSide,
    pub base: ConflictSide,
    pub right: ConflictSide,
    pub result: String,
    pub marker_length: u32,
    pub side_count: u32,
    pub is_text: bool,
    pub hunks: Vec<MergeEditorHunk>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ConflictSide {
    pub content: String,
    /// Short name derived from jj labels: the role when jj recorded one, otherwise the bookmark or change.
    pub label: Option<String>,
    /// The bookmark or change behind a role name.
    pub detail: Option<String>,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeHunkChoice {
    Left,
    Base,
    Right,
    LeftThenRight,
    RightThenLeft,
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeHunkSource {
    Left,
    Base,
    Right,
}

impl MergeHunkSource {
    pub fn label(self) -> String {
        match self {
            Self::Left => jayjay_i18n::repo::left(),
            Self::Base => jayjay_i18n::repo::base(),
            Self::Right => jayjay_i18n::repo::right(),
        }
    }
}

impl ConflictEditorData {
    pub fn side(&self, source: MergeHunkSource) -> &ConflictSide {
        match source {
            MergeHunkSource::Left => &self.left,
            MergeHunkSource::Base => &self.base,
            MergeHunkSource::Right => &self.right,
        }
    }

    pub fn side_name(&self, source: MergeHunkSource) -> String {
        self.side(source)
            .label
            .clone()
            .unwrap_or_else(|| source.label())
    }

    pub fn side_title(&self, source: MergeHunkSource) -> String {
        let name = self.side_name(source);
        match &self.side(source).detail {
            Some(detail) => format!("{name} · {detail}"),
            None => name,
        }
    }

    /// Instructions a coding agent working in `workspace` can follow to resolve this conflict itself.
    pub fn agent_prompt(&self, workspace: &str) -> String {
        let mut prompt = format!(
            "Resolve the merge conflict in `{}` in the jj repository at `{workspace}`.\n\nThe conflict is in change `{}`",
            self.path, self.change_id
        );
        prompt.push_str(if self.is_working_copy {
            ", the working copy.\n"
        } else {
            ". It is not the working copy: resolve it in a new change on top (`jj new`) and squash the result into it.\n"
        });
        for source in [MergeHunkSource::Left, MergeHunkSource::Right] {
            prompt.push_str(&format!("- {}", self.side_title(source)));
            if let Some(subject) = self
                .side(source)
                .description
                .lines()
                .next()
                .filter(|line| !line.is_empty())
            {
                prompt.push_str(&format!(": {subject}"));
            }
            prompt.push('\n');
        }
        prompt.push_str(
            "\nKeep what each side intended, remove every conflict marker, and leave the rest of the file unchanged.\n",
        );
        prompt
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeHunkPick {
    pub index: u32,
    pub source: MergeHunkChoice,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MergeEditorHunk {
    pub index: u32,
    /// Initial ordinal among byte-identical raw blocks; remaining identical conflicts become interchangeable as earlier blocks are resolved.
    pub occurrence: u32,
    pub raw: String,
    pub left: String,
    pub base: String,
    pub right: String,
}

impl MergeEditorHunk {
    // Identical blocks become interchangeable as earlier occurrences are resolved.
    pub fn occurrence_start(&self, result: &str) -> Option<usize> {
        if self.raw.is_empty() {
            return None;
        }
        result
            .match_indices(&self.raw)
            .take((self.occurrence as usize).saturating_add(1))
            .last()
            .map(|(start, _)| start)
    }

    pub fn is_unresolved(&self, result: &str) -> bool {
        self.occurrence_start(result).is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergePane {
    Left,
    Base,
    Right,
    Result,
}
