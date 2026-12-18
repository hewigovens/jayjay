use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::Value;

use crate::repo::environment::{command, wait_for_stdout};
use crate::repo::hosted_repo::RepoHost;
use crate::repo::pull_requests::tangled::valid_did;
use crate::types::{JayError, JayResult};

pub(crate) struct TangledCli(String);

impl TangledCli {
    fn command() -> Command {
        let mut cmd = command("tangled");
        cmd.args(["--no-pager", "--color", "never"])
            .stdin(Stdio::null());
        cmd
    }

    pub(crate) fn current(checkout: Option<&Path>) -> JayResult<Self> {
        let hint = || JayError::internal(RepoHost::Tangled.sign_in_hint());
        let mut command = Self::command();
        if let Some(path) = checkout {
            command.current_dir(path);
        }
        let child = command
            .args(["auth", "status", "--template", "json"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| hint())?;
        let json = wait_for_stdout(child, Duration::from_secs(5)).ok_or_else(hint)?;
        let accounts: Vec<Value> = serde_json::from_str(&json)
            .map_err(|_| JayError::internal("Invalid Tangled CLI account list."))?;
        Self::active(&accounts).ok_or_else(hint)
    }

    pub(crate) fn active(accounts: &[Value]) -> Option<Self> {
        let account = accounts
            .iter()
            .find(|a| a["current"] == true && a["valid"] == true)?;
        let did = account["did"].as_str().filter(|did| valid_did(did))?;
        Some(Self(did.into()))
    }

    pub(crate) fn pull(&self, slug: &str, args: &[&str]) -> Command {
        let mut cmd = Self::command();
        cmd.args(["--repo", slug, "--user", &self.0, "pull"])
            .args(args)
            .args(["--template", "json"]);
        cmd
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ignores_other_accounts_and_pins_the_active_login() {
        let mut accounts = [
            json!({"current":false,"valid":true,"did":"did:plc:other"}),
            json!({"current":true,"valid":false,"did":"did:plc:alice"}),
        ];
        assert!(TangledCli::active(&accounts).is_none());
        accounts[1]["valid"] = json!(true);
        let cmd = TangledCli::active(&accounts)
            .unwrap()
            .pull("alice.dev/project", &["create"]);
        let args: Vec<_> = cmd.get_args().collect();
        assert!(
            args.windows(2)
                .any(|pair| pair == ["--user", "did:plc:alice"])
        );
    }
}
