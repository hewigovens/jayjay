use jj_lib::config::{ConfigFile, ConfigSource};

use super::ConfigEnv;
use crate::repo::Repo;
use crate::types::{JayError, JayResult};

const KEY: &str = "jayjay.alias";

impl Repo {
    pub fn repository_alias(&self) -> JayResult<Option<String>> {
        let Some(path) = ConfigEnv::from_environment().existing_repo_config(&self.repo_path)?
        else {
            return Ok(None);
        };
        let file =
            ConfigFile::load_or_empty(ConfigSource::Repo, path).map_err(JayError::internal)?;
        Ok(file
            .layer()
            .look_up_item(KEY)
            .ok()
            .flatten()
            .and_then(|value| value.as_str())
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned))
    }

    pub fn set_repository_alias(&self, alias: &str) -> JayResult<Option<String>> {
        let env = ConfigEnv::from_environment();
        let alias = alias.trim();
        let alias = (!alias.is_empty()).then_some(alias);
        let path = match alias {
            Some(_) => Some(env.repo_config_for_write(&self.repo_path)?),
            None => env.existing_repo_config(&self.repo_path)?,
        };
        let Some(path) = path else {
            return Ok(None);
        };
        let mut file =
            ConfigFile::load_or_empty(ConfigSource::Repo, path).map_err(JayError::internal)?;
        match alias {
            Some(value) => file.set_value(KEY, value),
            None => file.delete_value(KEY),
        }
        .map_err(JayError::internal)?;
        file.save().map_err(JayError::internal)?;
        Ok(alias.map(str::to_owned))
    }
}

#[cfg(test)]
mod tests {
    use crate::repo::Repo;
    use jj_test::{init_jj_repo, run_jj_in};

    #[test]
    fn repository_alias_round_trips_through_jj_and_sibling_workspaces() {
        let dir = init_jj_repo();
        let root = dir.path().join("repo");
        let sibling = dir.path().join("sibling");
        run_jj_in(&root, &["workspace", "add", sibling.to_str().unwrap()]);
        run_jj_in(&root, &["config", "set", "--repo", "jayjay.other", "keep"]);
        let repo = Repo::open(&root).unwrap();
        let other = Repo::open(&sibling).unwrap();
        assert_eq!(repo.repository_alias().unwrap(), None);
        assert_eq!(
            repo.set_repository_alias("  jj configs  ")
                .unwrap()
                .as_deref(),
            Some("jj configs")
        );
        assert_eq!(
            other.repository_alias().unwrap().as_deref(),
            Some("jj configs")
        );
        assert_eq!(
            String::from_utf8(run_jj_in(&sibling, &["config", "get", "jayjay.alias"]).stdout)
                .unwrap()
                .trim(),
            "jj configs"
        );
        assert_eq!(other.set_repository_alias("  ").unwrap(), None);
        assert_eq!(repo.repository_alias().unwrap(), None);
        assert_eq!(
            String::from_utf8(run_jj_in(&root, &["config", "get", "jayjay.other"]).stdout)
                .unwrap()
                .trim(),
            "keep"
        );
    }
}
