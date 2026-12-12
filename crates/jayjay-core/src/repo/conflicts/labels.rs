use jayjay_i18n::merge;
use jj_lib::git::REMOTE_NAME_FOR_LOCAL_GIT_REPO;
use jj_lib::object_id::{HexPrefix, PrefixResolution};
use jj_lib::repo::{ReadonlyRepo, Repo as _};

use crate::repo::support::block_on;
use crate::{Abbreviate, ConflictSide};

/// Keeps a long change title from widening every control that names the side.
const SUBJECT_LIMIT: usize = 40;

pub(super) fn side(
    repo: &ReadonlyRepo,
    content: String,
    label: Option<&str>,
    base: bool,
) -> ConflictSide {
    let fallback = base.then(merge::common_ancestor);
    let Some(label) = label else {
        return ConflictSide {
            content,
            label: fallback,
            detail: None,
            description: String::new(),
        };
    };
    let (identity, role) = [
        (" (rebased revision)", merge::rebased as fn() -> String),
        (" (rebase destination)", merge::destination),
        (" (reverted revision)", merge::reverted),
        (" (parents of reverted revision)", merge::revert_parents),
        (" (revert destination)", merge::revert_destination),
        (" (squashed revision)", merge::squashed),
        (" (parents of squashed revision)", merge::common_ancestor),
        (" (original parents)", merge::common_ancestor),
        (" (new parents)", merge::destination),
        (" (original revision)", merge::original),
        (" (parents of rebased revision)", merge::common_ancestor),
    ]
    .into_iter()
    .find_map(|(suffix, name)| label.strip_suffix(suffix).map(|id| (id, Some(name()))))
    .unwrap_or((label, fallback));
    let (identity, description) = commit_name(repo, identity, base)
        .unwrap_or_else(|| (identity.abbreviated(SUBJECT_LIMIT), identity.to_owned()));
    let (label, detail) = match role {
        Some(role) => (role, Some(identity)),
        None => (identity, None),
    };
    ConflictSide {
        content,
        label: Some(label),
        detail,
        description,
    }
}

fn commit_name(repo: &ReadonlyRepo, identity: &str, base: bool) -> Option<(String, String)> {
    let mut words = identity.split_whitespace();
    let change = words.next()?;
    let prefix = HexPrefix::try_from_hex(words.next()?)?;
    let PrefixResolution::SingleMatch(id) =
        block_on(repo.index().resolve_commit_id_prefix(&prefix)).ok()?
    else {
        return None;
    };
    let commit = repo.store().get_commit(&id).ok()?;
    if commit.conflict_label() != identity {
        return None;
    }
    let view = repo.view();
    let bookmark = if base {
        None
    } else {
        view.all_remote_bookmarks()
            .find(|(symbol, remote)| {
                symbol.remote != REMOTE_NAME_FOR_LOCAL_GIT_REPO
                    && remote.target.as_normal() == Some(&id)
            })
            .map(|(symbol, _)| format!("{}@{}", symbol.name.as_str(), symbol.remote.as_str()))
            .or_else(|| {
                view.local_bookmarks()
                    .find(|(_, target)| target.as_normal() == Some(&id))
                    .map(|(name, _)| name.as_str().to_owned())
            })
    };
    let name = bookmark.unwrap_or_else(|| match identity.split_once(" \"") {
        Some((_, subject)) => format!(
            "{change} \"{}\"",
            subject
                .strip_suffix('"')
                .unwrap_or(subject)
                .abbreviated(SUBJECT_LIMIT)
        ),
        None => change.to_owned(),
    });
    Some((name, commit.description().to_owned()))
}
