use jayjay_i18n::merge;
use jayjay_primitives::Abbreviate;

/// Keeps a long change title from widening every control that names the side.
const SUBJECT_LIMIT: usize = 40;

/// One side of a conflict as jj labels it: `change commit "subject" (role)`.
pub struct ConflictSideLabel<'a> {
    pub role: Option<String>,
    pub identity: &'a str,
}

impl<'a> ConflictSideLabel<'a> {
    pub fn parse(label: &'a str) -> Self {
        [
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
        .find_map(|(suffix, role)| {
            let identity = label.strip_suffix(suffix)?;
            Some(Self {
                role: Some(role()),
                identity,
            })
        })
        .unwrap_or(Self {
            role: None,
            identity: label,
        })
    }

    /// The change id, when jj recorded a change rather than a plain name such as `side #1`.
    pub fn change_id(&self) -> Option<&'a str> {
        let mut words = self.identity.split_whitespace();
        let change = words.next()?;
        let commit = words.next()?;
        (commit.len() >= 8 && commit.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(change)
    }

    /// `change "subject"`, or the recorded name when the side is not a change.
    pub fn title(&self) -> String {
        let Some(change) = self.change_id() else {
            return self.identity.abbreviated(SUBJECT_LIMIT);
        };
        match self.identity.split_once(" \"") {
            Some((_, subject)) => {
                let subject = subject
                    .strip_suffix('"')
                    .unwrap_or(subject)
                    .abbreviated(SUBJECT_LIMIT);
                format!("{change} \"{subject}\"")
            }
            None => change.to_owned(),
        }
    }
}
