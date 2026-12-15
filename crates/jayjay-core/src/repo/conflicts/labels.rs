use jayjay_i18n::merge;
use jj_lib::git::REMOTE_NAME_FOR_LOCAL_GIT_REPO;
use jj_lib::object_id::{HexPrefix, PrefixResolution};
use jj_lib::repo::{ReadonlyRepo, Repo as _};

use crate::ConflictSide;
use crate::diff::ConflictSideLabel;
use crate::repo::support::block_on;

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
    let side = ConflictSideLabel::parse(label);
    let (identity, description) =
        commit_name(repo, &side, base).unwrap_or_else(|| (side.title(), side.identity.to_owned()));
    let (label, detail) = match side.role.or(fallback) {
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

fn commit_name(
    repo: &ReadonlyRepo,
    side: &ConflictSideLabel<'_>,
    base: bool,
) -> Option<(String, String)> {
    let prefix = HexPrefix::try_from_hex(side.identity.split_whitespace().nth(1)?)?;
    let PrefixResolution::SingleMatch(id) =
        block_on(repo.index().resolve_commit_id_prefix(&prefix)).ok()?
    else {
        return None;
    };
    let commit = repo.store().get_commit(&id).ok()?;
    if commit.conflict_label() != side.identity {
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
    let name = bookmark.unwrap_or_else(|| side.title());
    Some((name, commit.description().to_owned()))
}
