use super::state::CompareState;
use crate::{ChangeInfo, ShortId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParentCompare {
    pub label: String,
    pub state: CompareState,
}

impl ParentCompare {
    /// A change with one parent already shows this comparison as its own diff.
    pub fn choices(merge: &ChangeInfo, changes: &[ChangeInfo]) -> Vec<Self> {
        if merge.parents.len() < 2 {
            return Vec::new();
        }
        merge
            .parents
            .iter()
            .zip(1..)
            .map(|(parent, index)| Self {
                label: jayjay_i18n::menu::parent_numbered(index, &summary(parent, changes)),
                state: CompareState::from_parent(parent, merge, changes),
            })
            .collect()
    }
}

/// A parent outside the loaded graph has only its commit id to show.
fn summary(parent: &str, changes: &[ChangeInfo]) -> String {
    let short_commit: String = parent.chars().take(ShortId::LABEL_CHARS).collect();
    match changes.iter().find(|change| change.commit_id.id == parent) {
        Some(change) => format!("{short_commit} · {}", change.menu_summary()),
        None => short_commit,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::change;
    use super::*;

    #[test]
    fn a_merge_offers_each_parent_with_its_summary_and_a_change_with_one_parent_offers_none() {
        let mut merge = change("merge", &[]);
        let mut first = change("first", &["main"]);
        first.description = format!("{}\n\nbody", "long ".repeat(12));
        merge.parents = vec!["first-commit".to_owned(), "0123456789abcdef".to_owned()];
        let changes = [merge.clone(), first];

        let [loaded, hidden] = ParentCompare::choices(&merge, &changes)
            .try_into()
            .expect("two parents");
        assert_eq!(
            loaded.label,
            format!("Parent 1: first-co · main · {}…", "long ".repeat(8))
        );
        assert_eq!(loaded.state.from_rev, "first-commit");
        assert_eq!(loaded.state.to_rev, "merge");
        assert_eq!(loaded.state.source_change_id, None);
        assert_eq!(loaded.state.target_change_id.as_deref(), Some("merge"));
        assert_eq!(loaded.state.display.from, "main");
        assert_eq!(hidden.label, "Parent 2: 01234567");
        assert_eq!(hidden.state.display.from, "01234567");

        merge.parents.truncate(1);
        assert!(ParentCompare::choices(&merge, &changes).is_empty());
    }
}
