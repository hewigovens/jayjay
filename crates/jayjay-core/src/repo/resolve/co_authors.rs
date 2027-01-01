use jj_lib::backend::Signature;
use jj_lib::commit::Commit as JjCommit;
use jj_lib::trailer::parse_description_trailers;

use crate::github_alias;
use crate::types::CommitAuthor;

const CO_AUTHORED_BY: &str = "Co-authored-by";

/// The author, then everyone else the commit credits.
pub(super) fn credits(commit: &JjCommit) -> (CommitAuthor, Vec<CommitAuthor>) {
    let mut author = commit_author(commit.author());
    let committer = commit_author(commit.committer());
    let timestamp = committer.timestamp_millis;
    let description = commit.description();
    // The trailer parser compiles a regex per call, too slow for every graph row.
    let has_trailer = description
        .as_bytes()
        .windows(CO_AUTHORED_BY.len())
        .any(|window| window.eq_ignore_ascii_case(CO_AUTHORED_BY.as_bytes()));
    let trailers = if has_trailer {
        parse_description_trailers(description)
    } else {
        Vec::new()
    };
    let trailers = trailers
        .into_iter()
        .filter(|trailer| trailer.key.eq_ignore_ascii_case(CO_AUTHORED_BY))
        .filter_map(|trailer| parse_identity(&trailer.value, timestamp));
    let committer = (!committer.is_unknown() && !github_alias::is_web_flow(&committer.email))
        .then_some(committer);

    let mut co_authors: Vec<CommitAuthor> = Vec::new();
    for person in trailers {
        if !person.is_same_person(&author) && !co_authors.iter().any(|p| p.is_same_person(&person))
        {
            co_authors.push(person);
        }
    }
    if let Some(committer) = committer
        && !credit_committer(&committer, &mut author, &mut co_authors)
    {
        co_authors.push(committer);
    }
    (author, co_authors)
}

/// Whether the committer is someone already credited. A trailer names a person on purpose, but tools record the committer, so there a shared name means the same person on another machine.
fn credit_committer(
    committer: &CommitAuthor,
    author: &mut CommitAuthor,
    co_authors: &mut [CommitAuthor],
) -> bool {
    let mut people = std::iter::once(author).chain(co_authors);
    let mut namesake = None;
    for person in &mut people {
        if person.is_same_person(committer) {
            return true;
        }
        if namesake.is_none() && person.shares_name(committer) {
            namesake = Some(person);
        }
    }
    let Some(person) = namesake else {
        return false;
    };
    person.committed_as = Some(committer.email.clone());
    true
}

pub(super) fn commit_author(signature: &Signature) -> CommitAuthor {
    CommitAuthor::new(
        signature.name.clone(),
        signature.email.clone(),
        signature.timestamp.timestamp.0,
    )
}

fn parse_identity(value: &str, timestamp_millis: i64) -> Option<CommitAuthor> {
    let (name, email) = match value
        .trim()
        .strip_suffix('>')
        .and_then(|v| v.rsplit_once('<'))
    {
        Some((name, email)) => (name.trim(), email.trim()),
        None => (value.trim(), ""),
    };
    (!name.is_empty() || !email.is_empty())
        .then(|| CommitAuthor::new(name, email, timestamp_millis))
}
