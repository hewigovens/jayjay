use std::collections::HashMap;
use std::time::{Duration, Instant};

use jj_lib::backend::CommitId;
use jj_lib::op_store::RefTarget;
use jj_lib::ref_name::{RemoteName, RemoteRefSymbolBuf};

use crate::repo::{Repo, SyncToken};
use crate::types::*;

const CHECK_INTERVAL: Duration = Duration::from_secs(10 * 60);
const CHECK_TIMEOUT: Duration = Duration::from_secs(20);

/// The check runs unasked, so it fails rather than raise a credential prompt.
const NO_PROMPTS: [(&str, &str); 4] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_ASKPASS", ""),
    ("SSH_ASKPASS_REQUIRE", "never"),
    ("GCM_INTERACTIVE", "never"),
];

/// Each outdated bookmark keeps the target it had at the check; once that moves, it was fetched or pushed.
#[derive(Default)]
pub(crate) struct RemoteCheck {
    checked_at: Option<Instant>,
    outdated: Vec<(RemoteRefSymbolBuf, RefTarget)>,
}

impl RemoteCheck {
    /// Stamped before the round trip, so an unreachable remote waits out the interval too.
    fn start_if_due(&mut self) -> bool {
        let due = self
            .checked_at
            .is_none_or(|at| at.elapsed() >= CHECK_INTERVAL);
        if due {
            self.checked_at = Some(Instant::now());
        }
        due
    }

    fn apply_remote_check(
        &mut self,
        remote: &str,
        result: Option<Vec<(RemoteRefSymbolBuf, RefTarget)>>,
    ) {
        let Some(entries) = result else {
            return;
        };
        self.outdated
            .retain(|(symbol, _)| symbol.remote.as_str() != remote);
        self.outdated.extend(entries);
    }
}

impl Repo {
    pub fn check_remote_updates(&self, sync: &SyncToken) -> JayResult<Vec<String>> {
        if self.remote_check.lock().unwrap().start_if_due() {
            let _enter = sync.enter();
            let _deadline = sync.cancel_after(CHECK_TIMEOUT);
            let mut results = Vec::new();
            for remote in self.fetch_remotes() {
                let tracked = self.tracked_bookmarks_on(&remote);
                if tracked.is_empty() {
                    results.push((remote, Some(Vec::new())));
                    continue;
                }
                match self.remote_branch_heads(&remote) {
                    Ok(heads) => {
                        let entries = tracked
                            .into_iter()
                            .filter(|(symbol, target)| {
                                target.as_normal() != heads.get(symbol.name.as_str())
                            })
                            .collect();
                        results.push((remote, Some(entries)));
                    }
                    Err(JayError::Canceled) => return Err(JayError::Canceled),
                    Err(_) => results.push((remote, None)),
                }
            }
            let mut state = self.remote_check.lock().unwrap();
            for (remote, entries) in results {
                state.apply_remote_check(&remote, entries);
            }
        }
        Ok(self.remote_updates())
    }

    pub(crate) fn remote_updates(&self) -> Vec<String> {
        let repo = self.get_repo();
        let mut updates: Vec<String> = self
            .remote_check
            .lock()
            .unwrap()
            .outdated
            .iter()
            .filter(|(symbol, target)| {
                let remote_ref = repo.view().get_remote_bookmark(symbol.as_ref());
                remote_ref.is_tracked() && remote_ref.target == *target
            })
            .map(|(symbol, _)| symbol.to_string())
            .collect();
        updates.sort();
        updates
    }

    fn tracked_bookmarks_on(&self, remote: &str) -> Vec<(RemoteRefSymbolBuf, RefTarget)> {
        let remote = RemoteName::new(remote);
        self.get_repo()
            .view()
            .remote_bookmarks(remote)
            .filter(|(_, remote_ref)| remote_ref.is_tracked())
            .map(|(name, remote_ref)| {
                (
                    name.to_remote_symbol(remote).to_owned(),
                    remote_ref.target.clone(),
                )
            })
            .collect()
    }

    fn remote_branch_heads(&self, remote: &str) -> JayResult<HashMap<String, CommitId>> {
        let context = "check remote for updates";
        let mut command = self.store_git_command(context)?;
        command
            .envs(NO_PROMPTS)
            .args(["ls-remote", "--heads", "--", remote]);
        let output = self.running_jj_processes.output(&mut command, context)?;
        self.ensure_success(&output, context)?;
        Ok(branch_heads(&Self::stdout_text(&output)))
    }
}

fn branch_heads(ls_remote: &str) -> HashMap<String, CommitId> {
    ls_remote
        .lines()
        .filter_map(|line| {
            let (commit, reference) = line.split_once('\t')?;
            let name = reference.strip_prefix("refs/heads/")?;
            Some((name.to_owned(), CommitId::try_from_hex(commit)?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use jj_lib::ref_name::{RefName, RemoteName};

    use super::*;

    #[test]
    fn failed_remote_check_preserves_prior_outdated_entries() {
        let mut check = RemoteCheck::default();
        let origin_main = RefName::new("main")
            .to_remote_symbol(RemoteName::new("origin"))
            .to_owned();
        let upstream_dev = RefName::new("dev")
            .to_remote_symbol(RemoteName::new("upstream"))
            .to_owned();

        check.apply_remote_check(
            "origin",
            Some(vec![(origin_main.clone(), RefTarget::absent())]),
        );
        check.apply_remote_check(
            "upstream",
            Some(vec![(upstream_dev.clone(), RefTarget::absent())]),
        );

        // A failed check for origin keeps origin's prior entries intact.
        check.apply_remote_check("origin", None);
        assert_eq!(check.outdated.len(), 2);

        // A succeeding check for origin replaces only origin's entries.
        check.apply_remote_check("origin", Some(Vec::new()));
        assert_eq!(check.outdated.len(), 1);
        assert_eq!(check.outdated[0].0, upstream_dev);
    }
}
