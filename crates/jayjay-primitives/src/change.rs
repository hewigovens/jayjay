use crate::Abbreviate;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CommitAuthor {
    pub name: String,
    pub email: String,
    pub timestamp_millis: i64,
    /// The email this person committed with, when it is another one.
    #[serde(default)]
    pub committed_as: Option<String>,
}

impl CommitAuthor {
    pub fn new(name: impl Into<String>, email: impl Into<String>, timestamp_millis: i64) -> Self {
        Self {
            name: name.into(),
            email: email.into(),
            timestamp_millis,
            committed_as: None,
        }
    }

    pub fn empty(timestamp_millis: i64) -> Self {
        Self::new("", "", timestamp_millis)
    }

    pub fn display_name(&self) -> &str {
        if !self.name.is_empty() {
            &self.name
        } else if !self.email.is_empty() {
            &self.email
        } else {
            "(no name set)"
        }
    }

    pub fn is_unknown(&self) -> bool {
        self.name.is_empty() && self.email.is_empty()
    }

    pub fn is_same_person(&self, other: &Self) -> bool {
        if self.email.is_empty() || other.email.is_empty() {
            self.shares_name(other)
        } else {
            self.email.eq_ignore_ascii_case(&other.email)
        }
    }

    pub fn shares_name(&self, other: &Self) -> bool {
        !self.name.is_empty() && self.name == other.name
    }

    /// "Alice <alice@example.com>", naming whichever half is missing.
    pub fn identity(&self) -> String {
        if self.email.is_empty() {
            format!(
                "{} {}",
                self.display_name(),
                jayjay_i18n::repo::no_email_set()
            )
        } else if self.name.is_empty() {
            self.email.clone()
        } else {
            format!("{} <{}>", self.name, self.email)
        }
    }

    /// The identity, and the other email this person committed with.
    pub fn tooltip(&self) -> String {
        let identity = self.identity();
        match &self.committed_as {
            Some(email) => format!(
                "{identity}\n{}",
                jayjay_i18n::repo::also_committed_as(email)
            ),
            None => identity,
        }
    }
}

/// An id (change-id or commit-id) paired with the length of its shortest unique prefix among visible commits; shells highlight that prefix and dim the rest.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShortId {
    pub id: String,
    pub short_len: u32,
}

impl ShortId {
    pub fn new(id: String, short_len: u32) -> Self {
        Self { id, short_len }
    }

    pub fn as_str(&self) -> &str {
        &self.id
    }

    pub const LABEL_CHARS: usize = 8;

    pub fn prefix(&self, max_chars: usize) -> String {
        self.id.chars().take(max_chars).collect()
    }

    pub fn unique_prefix(&self) -> String {
        self.prefix(self.short_len as usize)
    }
}

impl std::ops::Deref for ShortId {
    type Target = str;
    fn deref(&self) -> &str {
        &self.id
    }
}

impl PartialEq<str> for ShortId {
    fn eq(&self, other: &str) -> bool {
        self.id == other
    }
}

impl PartialEq<String> for ShortId {
    fn eq(&self, other: &String) -> bool {
        &self.id == other
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "VersionFlags", into = "VersionFlags")]
pub enum ChangeVersion {
    Unique,
    Divergent,
    Hidden,
}

// Older SSH helpers use two flags and may report a hidden predecessor as divergent.
#[derive(serde::Serialize, serde::Deserialize)]
struct VersionFlags {
    is_divergent: bool,
    #[serde(default)]
    is_hidden: bool,
}

impl From<VersionFlags> for ChangeVersion {
    fn from(flags: VersionFlags) -> Self {
        if flags.is_hidden {
            Self::Hidden
        } else if flags.is_divergent {
            Self::Divergent
        } else {
            Self::Unique
        }
    }
}

impl From<ChangeVersion> for VersionFlags {
    fn from(version: ChangeVersion) -> Self {
        Self {
            is_divergent: version == ChangeVersion::Divergent,
            is_hidden: version == ChangeVersion::Hidden,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ChangeInfo {
    pub change_id: ShortId,
    pub commit_id: ShortId,
    pub description: String,
    pub author: CommitAuthor,
    /// A committer other than the author, then each `Co-authored-by` trailer, as GitHub credits them.
    pub co_authors: Vec<CommitAuthor>,
    /// Committer timestamp, which `jj log` shows.
    pub committed_at_millis: i64,
    pub parents: Vec<String>,
    pub bookmarks: Vec<String>,
    pub tags: Vec<String>,
    /// Other workspaces whose working copy sits on this commit; the current workspace shows as `@` instead.
    pub workspaces: Vec<String>,
    pub is_working_copy: bool,
    pub has_conflict: bool,
    pub is_empty: bool,
    pub is_immutable: bool,
    #[serde(flatten)]
    pub version: ChangeVersion,
    /// Whether the first parent, the one squashing folds into, is immutable.
    #[serde(default)]
    pub has_immutable_parent: bool,
    pub new_change: NewChangeEligibility,
}

impl ChangeInfo {
    pub fn is_divergent(&self) -> bool {
        self.version == ChangeVersion::Divergent
    }

    pub fn is_hidden(&self) -> bool {
        self.version == ChangeVersion::Hidden
    }

    pub fn is_root(&self) -> bool {
        self.parents.is_empty()
            && !self.commit_id.id.is_empty()
            && self.commit_id.id.bytes().all(|b| b == b'0')
    }

    /// Divergent siblings and hidden versions share a change id, so only the commit id names one of them.
    pub fn selection_id(&self) -> &ShortId {
        if self.version != ChangeVersion::Unique {
            &self.commit_id
        } else {
            &self.change_id
        }
    }

    pub fn selection_revision(&self) -> &str {
        &self.selection_id().id
    }

    /// A hidden version never answers to its change id, which names the visible one.
    pub fn matches_revision(&self, rev: &str) -> bool {
        self.commit_id.id == rev || (!self.is_hidden() && self.change_id.id == rev)
    }

    /// An undescribed working copy is described in its commit box instead.
    pub fn edits_description_in_header(&self) -> bool {
        !self.is_immutable && !(self.is_working_copy && self.description.trim().is_empty())
    }

    /// Review marks are keyed by change id, so a divergent change other than @ cannot carry them unambiguously.
    pub fn accepts_review_marks(&self) -> bool {
        !self.is_immutable && (self.is_working_copy || !self.is_divergent())
    }

    /// Conflicted bookmarks lead, so a shortened list never hides them.
    pub fn bookmarks_conflicted_first(&self, is_conflicted: impl Fn(&str) -> bool) -> Vec<String> {
        let mut bookmarks = self.bookmarks.clone();
        bookmarks.sort_by_key(|name| !is_conflicted(name));
        bookmarks
    }

    /// The lines of the details card: author, date, change and commit, then what else the change has.
    pub fn details_line_count(&self) -> u32 {
        let optional = [
            self.co_authors.is_empty(),
            self.parents.is_empty(),
            self.bookmarks.is_empty(),
            self.tags.is_empty(),
        ];
        4 + optional
            .iter()
            .map(|absent| u32::from(!absent))
            .sum::<u32>()
    }

    /// "Alice", "Alice and Bob", or "Alice and 2 others", as GitHub credits a commit.
    pub fn credit_line(&self) -> String {
        let author = self.author.display_name();
        match self.co_authors.as_slice() {
            [] => author.to_owned(),
            [other] => format!("{author} and {}", other.display_name()),
            others => format!("{author} and {} others", others.len()),
        }
    }

    pub fn label(&self) -> String {
        if let Some(name) = self.bookmarks.first().or(self.tags.first())
            && !name.is_empty()
        {
            return name.clone();
        }
        if self.is_working_copy {
            return "@".to_owned();
        }
        self.change_id.prefix(ShortId::LABEL_CHARS)
    }

    /// The first bookmark and first description line, shortened for a menu entry.
    pub fn menu_summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(bookmark) = self.bookmarks.first().filter(|name| !name.is_empty()) {
            parts.push(bookmark.abbreviated(24));
        }
        let description = self.description.lines().next().unwrap_or("").trim();
        parts.push(if description.is_empty() {
            jayjay_i18n::repo::no_description_placeholder()
        } else {
            description.abbreviated(40)
        });
        parts.join(" · ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct NewChangeEligibility {
    pub on_top: bool,
    pub before: bool,
    pub after: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum InsertPosition {
    Before,
    After,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EvologEntry {
    pub change_id: ShortId,
    pub commit_id: ShortId,
    /// Operation timestamp (when this rewrite happened).
    pub timestamp_millis: i64,
    pub operation: String,
    /// Commit description at this point in evolution (often empty for snapshots).
    pub description: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GraphEntry {
    pub change: ChangeInfo,
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GraphEdge {
    /// Target commit_id (hex) this edge points to.
    pub target: String,
    pub edge_type: EdgeType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EdgeType {
    Direct,
    Indirect,
    Missing,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ChangeDetail {
    pub info: ChangeInfo,
    pub diff: Vec<super::DiffHunk>,
    /// Set by a summary that showed its files before pairing renames; the full summary replaces it.
    #[serde(default)]
    pub renames_pending: bool,
}

#[cfg(test)]
mod tests {
    use super::ShortId;

    #[test]
    fn short_id_prefix_is_bounded_by_the_available_id() {
        let id = ShortId::new("abcdefghijklmnop".to_owned(), 4);
        assert_eq!(id.prefix(12), "abcdefghijkl");
        assert_eq!(id.prefix(24), id.as_str());
    }
}

#[cfg(test)]
mod change_info_tests {
    use super::*;

    fn change(change_id: &str) -> ChangeInfo {
        ChangeInfo {
            change_id: ShortId::new(change_id.to_owned(), 1),
            commit_id: ShortId::new(format!("{change_id}-commit"), 1),
            description: String::new(),
            author: CommitAuthor::empty(0),
            co_authors: Vec::new(),
            committed_at_millis: 0,
            parents: Vec::new(),
            bookmarks: Vec::new(),
            tags: Vec::new(),
            workspaces: Vec::new(),
            is_working_copy: false,
            has_conflict: false,
            is_empty: false,
            is_immutable: false,
            version: ChangeVersion::Unique,
            has_immutable_parent: false,
            new_change: NewChangeEligibility {
                on_top: true,
                before: true,
                after: true,
            },
        }
    }

    #[test]
    fn a_change_resolves_by_commit_id_only_when_its_change_id_is_ambiguous() {
        let mut change = change("change-id");
        assert_eq!(change.selection_revision(), "change-id");

        change.version = ChangeVersion::Divergent;
        assert_eq!(change.selection_revision(), "change-id-commit");

        change.version = ChangeVersion::Hidden;
        assert_eq!(change.selection_revision(), "change-id-commit");
        assert!(change.matches_revision("change-id-commit"));
        assert!(!change.matches_revision("change-id"));
    }

    #[test]
    fn older_helpers_can_omit_visibility_or_report_both_flags() {
        let mut change = change("shared");
        change.version = ChangeVersion::Divergent;
        let mut wire = serde_json::to_value(change).unwrap();
        wire.as_object_mut().unwrap().remove("is_hidden");
        let visible: ChangeInfo = serde_json::from_value(wire.clone()).unwrap();
        assert!(visible.is_divergent());
        wire["is_hidden"] = true.into();
        let hidden: ChangeInfo = serde_json::from_value(wire).unwrap();
        assert!(hidden.is_hidden());
        assert!(!hidden.is_divergent());
        assert!(!hidden.matches_revision("shared"));
    }

    #[test]
    fn credit_line_names_one_co_author_and_counts_more() {
        let mut change = change("change-id");
        change.author = CommitAuthor::new("Alice", "alice@example.com", 0);
        assert_eq!(change.credit_line(), "Alice");
        assert_eq!(CommitAuthor::empty(0).display_name(), "(no name set)");

        change
            .co_authors
            .push(CommitAuthor::new("", "bob@example.com", 0));
        assert_eq!(change.credit_line(), "Alice and bob@example.com");

        change
            .co_authors
            .push(CommitAuthor::new("Carol", "carol@example.com", 0));
        assert_eq!(change.credit_line(), "Alice and 2 others");
    }

    #[test]
    fn identity_names_the_missing_half() {
        let identity = |name, email| CommitAuthor::new(name, email, 0).identity();
        assert_eq!(identity("Alice", "a@example.com"), "Alice <a@example.com>");
        assert_eq!(identity("", "a@example.com"), "a@example.com");
        assert_eq!(
            identity("Alice", ""),
            format!("Alice {}", jayjay_i18n::repo::no_email_set())
        );
    }

    #[test]
    fn tooltip_adds_the_email_someone_committed_with() {
        let mut alice = CommitAuthor::new("Alice", "a@example.com", 0);
        assert_eq!(alice.tooltip(), alice.identity());
        alice.committed_as = Some("a@home.example".to_owned());
        assert_eq!(
            alice.tooltip(),
            "Alice <a@example.com>\nAlso committed as a@home.example"
        );
    }

    #[test]
    fn conflicted_bookmarks_lead_and_the_rest_keep_their_order() {
        let mut change = change("change-id");
        change.bookmarks = ["b", "x", "a", "y"].map(str::to_owned).to_vec();
        assert_eq!(
            change.bookmarks_conflicted_first(|name| matches!(name, "x" | "y")),
            ["x", "y", "b", "a"]
        );
    }

    #[test]
    fn labels_prefer_bookmarks_then_tags_then_the_working_copy_over_change_ids() {
        let mut change = change("change-id-long");
        assert_eq!(change.label(), "change-i");

        change.is_working_copy = true;
        assert_eq!(change.label(), "@");

        change.tags.push("v1.0.0".to_owned());
        assert_eq!(change.label(), "v1.0.0");

        change.bookmarks.push("main".to_owned());
        assert_eq!(change.label(), "main");
    }
}
