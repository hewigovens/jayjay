use std::collections::HashMap;
use std::path::{Path, PathBuf};

use etcetera::BaseStrategy as _;
use jj_lib::config::{
    ConfigLayer, ConfigLoadError, ConfigResolutionContext, ConfigSource, StackedConfig,
};
use jj_lib::secure_config::{SecureConfig, metadata_path, read_metadata};
use jj_lib::settings::UserSettings;
use jj_lib::store_factories::read_store_type;
use jj_lib::workspace::WorkspaceLoader;

use super::super::platform;
use super::super::support::canonicalize;
use crate::types::*;

const ENV_OVERRIDES: [(&str, &str); 6] = [
    ("JJ_USER", "user.name"),
    ("JJ_EMAIL", "user.email"),
    ("JJ_TIMESTAMP", "debug.commit-timestamp"),
    ("JJ_OP_TIMESTAMP", "debug.operation-timestamp"),
    ("JJ_OP_HOSTNAME", "operation.hostname"),
    ("JJ_OP_USERNAME", "operation.username"),
];

/// jj's own aliases, so revsets and user aliases can build on names like `builtin_immutable_heads()`.
pub(crate) fn default_revset_aliases() -> ConfigLayer {
    ConfigLayer::parse(ConfigSource::Default, include_str!("revset_aliases.toml"))
        .expect("bundled jj revset aliases")
}

/// Config discovery mirroring the jj CLI: system, user, repo, and workspace layers, `JJ_*` overrides, and `[[--scope]]` tables resolved against the workspace being loaded.
pub(crate) struct ConfigEnv {
    home_dir: Option<PathBuf>,
    root_config_dir: Option<PathBuf>,
    config_paths: Vec<(ConfigSource, PathBuf)>,
    hostname: String,
    environment: HashMap<String, String>,
}

impl ConfigEnv {
    pub(crate) fn from_environment() -> Self {
        let home_dir = etcetera::home_dir().ok().map(|dir| canonicalize(&dir));
        let user_config_dir = etcetera::choose_base_strategy()
            .ok()
            .map(|strategy| strategy.config_dir());
        let system_config_dir = cfg!(unix).then(|| PathBuf::from("/etc"));
        let environment = std::env::vars_os()
            .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)))
            .collect();
        Self::new(
            home_dir,
            user_config_dir,
            system_config_dir,
            platform::hostname().to_string_lossy().into_owned(),
            environment,
        )
    }

    pub(super) fn new(
        home_dir: Option<PathBuf>,
        user_config_dir: Option<PathBuf>,
        system_config_dir: Option<PathBuf>,
        hostname: String,
        environment: HashMap<String, String>,
    ) -> Self {
        let root_config_dir = user_config_dir.map(|dir| dir.join("jj"));
        let config_paths = match environment.get("JJ_CONFIG") {
            Some(paths) => std::env::split_paths(paths)
                .filter(|path| !path.as_os_str().is_empty())
                .map(|path| (ConfigSource::User, path))
                .collect(),
            None => system_config_dir
                .iter()
                .flat_map(|dir| [dir.join("jj/config.toml"), dir.join("jj/conf.d")])
                .map(|path| (ConfigSource::System, path))
                .chain(
                    home_dir
                        .iter()
                        .map(|home| home.join(".jjconfig.toml"))
                        .chain(
                            root_config_dir
                                .iter()
                                .flat_map(|root| [root.join("config.toml"), root.join("conf.d")]),
                        )
                        .map(|path| (ConfigSource::User, path)),
                )
                .collect(),
        };
        Self {
            home_dir,
            root_config_dir,
            config_paths,
            hostname,
            environment,
        }
    }

    /// Settings for `loader`'s workspace, resolved the way `jj` run inside it would resolve them.
    pub(crate) fn settings_for_workspace(
        &self,
        loader: &dyn WorkspaceLoader,
    ) -> JayResult<UserSettings> {
        self.workspace_settings(loader.repo_path(), loader.workspace_root(), false)
    }

    pub(crate) fn workspace_settings(
        &self,
        repo: &Path,
        workspace: &Path,
        read_only: bool,
    ) -> JayResult<UserSettings> {
        let repo_path = canonicalize(repo);
        let workspace_path = canonicalize(workspace);

        let mut config = self
            .file_config()
            .map_err(|failure| JayError::internal(failure.message))?;
        let workspace_dir = workspace_path.join(".jj");
        for (dir, id_file, kind, source) in [
            (&repo_path, "config-id", "repos", ConfigSource::Repo),
            (
                &workspace_dir,
                "workspace-config-id",
                "workspaces",
                ConfigSource::Workspace,
            ),
        ] {
            let path = if read_only {
                self.existing_config_path(dir, id_file, kind)?
            } else {
                let secure = if source == ConfigSource::Repo {
                    SecureConfig::new_repo(dir.clone())
                } else {
                    SecureConfig::new_workspace(dir.clone())
                };
                self.secure_config_path(secure, kind)?
            };
            if let Some(path) = path {
                config.load_file(source, path).map_err(JayError::internal)?;
            }
        }
        config.add_layer(self.env_overrides_layer());

        let commit_backend_name = read_store_type("commit", repo_path.join("store/type")).ok();
        let context = ConfigResolutionContext {
            home_dir: self.home_dir.as_deref(),
            repo_path: Some(&repo_path),
            workspace_path: Some(&workspace_path),
            command: None,
            commit_backend_name: commit_backend_name.as_deref(),
            hostname: &self.hostname,
            environment: &self.environment,
        };
        let config = jj_lib::config::resolve(&config, &context).map_err(JayError::internal)?;
        UserSettings::from_config_and_home_dir(config, self.home_dir.clone())
            .map_err(JayError::internal)
    }

    /// The config `jj config list` sees outside any repository: system and user files under the environment layers, with `[[--scope]]` tables resolved for that command.
    pub(crate) fn user_level_config(&self) -> Result<StackedConfig, ConfigLoadFailure> {
        let mut config = self.file_config()?;
        config.add_layer(self.env_overrides_layer());
        let context = ConfigResolutionContext {
            home_dir: self.home_dir.as_deref(),
            repo_path: None,
            workspace_path: None,
            command: Some("config list"),
            commit_backend_name: None,
            hostname: &self.hostname,
            environment: &self.environment,
        };
        jj_lib::config::resolve(&config, &context).map_err(|error| ConfigLoadFailure {
            path: None,
            message: error.to_string(),
        })
    }

    /// One of the paths `jj config path --user` lists: the first user config file or directory that exists, else the file jj would create, which under `JJ_CONFIG` is the first path named there.
    pub(crate) fn user_config_path(&self) -> Option<PathBuf> {
        let user_paths: Vec<&PathBuf> = self
            .config_paths
            .iter()
            .filter(|(source, _)| *source == ConfigSource::User)
            .map(|(_, path)| path)
            .collect();
        if let Some(existing) = user_paths.iter().find(|path| path.exists()) {
            return Some((*existing).clone());
        }
        if self.environment.contains_key("JJ_CONFIG") {
            return user_paths.first().map(|path| (*path).clone());
        }
        self.root_config_dir
            .as_ref()
            .map(|root| root.join("config.toml"))
    }

    pub(super) fn existing_repo_config(&self, repo: &Path) -> JayResult<Option<PathBuf>> {
        self.existing_config_path(repo, "config-id", "repos")
    }

    pub(super) fn repo_config_for_write(&self, repo: &Path) -> JayResult<PathBuf> {
        let root = self
            .root_config_dir
            .as_ref()
            .ok_or_else(|| JayError::internal("no jj config directory"))?;
        SecureConfig::new_repo(repo.to_owned())
            .load_config(&mut rand::make_rng(), &root.join("repos"))
            .map_err(JayError::internal)?
            .config_file
            .ok_or_else(|| JayError::internal("no jj repo config file"))
    }

    fn file_config(&self) -> Result<StackedConfig, ConfigLoadFailure> {
        let mut config = StackedConfig::with_defaults();
        config.add_layer(default_revset_aliases());
        config.add_layer(self.env_base_layer());
        for (source, path) in &self.config_paths {
            let loaded = if path.is_dir() {
                config.load_dir(*source, path)
            } else if path.is_file() {
                config.load_file(*source, path)
            } else {
                continue;
            };
            loaded.map_err(|error| ConfigLoadFailure::from_load(error, path))?;
        }
        Ok(config)
    }

    // SecureConfig::maybe_load_config can migrate or create files. A reader only accepts an already associated config.
    fn existing_config_path(
        &self,
        dir: &Path,
        id_file: &str,
        kind: &str,
    ) -> JayResult<Option<PathBuf>> {
        let Some(root) = &self.root_config_dir else {
            return Ok(None);
        };
        let id = match std::fs::read_to_string(dir.join(id_file)) {
            Ok(id) => id,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(JayError::internal(e)),
        };
        if id.len() != 20 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(JayError::internal("Invalid jj config ID"));
        }
        let config_dir = root.join(kind).join(id);
        let file = config_dir.join("config.toml");
        if !file.is_file() {
            return Ok(None);
        }
        let metadata = read_metadata(&config_dir).map_err(JayError::internal)?;
        Ok((metadata_path(&metadata).map_err(JayError::internal)? == Some(dir)).then_some(file))
    }

    /// Per-repo and per-workspace config live under the user config dir, keyed by the id file jj keeps next to the repo.
    fn secure_config_path(&self, config: SecureConfig, kind: &str) -> JayResult<Option<PathBuf>> {
        let Some(root) = &self.root_config_dir else {
            return Ok(None);
        };
        let loaded = config
            .maybe_load_config(&mut rand::make_rng(), &root.join(kind))
            .map_err(JayError::internal)?;
        Ok(loaded.config_file.filter(|path| path.is_file()))
    }

    pub(crate) fn override_variable(key: &str) -> Option<&'static str> {
        ENV_OVERRIDES
            .iter()
            .find(|(_, overridden)| *overridden == key)
            .map(|(variable, _)| *variable)
    }

    fn env_base_layer(&self) -> ConfigLayer {
        let username = self
            .environment
            .get("USER")
            .or_else(|| self.environment.get("USERNAME"));
        env_layer(
            ConfigSource::EnvBase,
            [
                ("operation.hostname", Some(&self.hostname)),
                ("operation.username", username),
            ],
        )
    }

    fn env_overrides_layer(&self) -> ConfigLayer {
        env_layer(
            ConfigSource::EnvOverrides,
            ENV_OVERRIDES.map(|(variable, key)| (key, self.environment.get(variable))),
        )
    }
}

/// A config file that could not be read or parsed, named so the Settings tab can offer to open it.
pub(crate) struct ConfigLoadFailure {
    pub(crate) path: Option<PathBuf>,
    pub(crate) message: String,
}

impl ConfigLoadFailure {
    fn from_load(error: ConfigLoadError, requested: &Path) -> Self {
        let path = match &error {
            ConfigLoadError::Read(path_error) => Some(path_error.path.clone()),
            ConfigLoadError::Parse { source_path, .. } => source_path.clone(),
        };
        Self {
            path: path.or_else(|| Some(requested.to_path_buf())),
            message: JayError::internal(error).to_string(),
        }
    }
}

fn env_layer<'a>(
    source: ConfigSource,
    values: impl IntoIterator<Item = (&'static str, Option<&'a String>)>,
) -> ConfigLayer {
    let mut layer = ConfigLayer::empty(source);
    for (key, value) in values {
        if let Some(value) = value {
            layer
                .set_value(key, value.as_str())
                .expect("static config key");
        }
    }
    layer
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use jj_lib::settings::UserSettings;
    use jj_lib::workspace::{DefaultWorkspaceLoaderFactory, WorkspaceLoaderFactory as _};
    use tempfile::TempDir;

    use super::ConfigEnv;

    struct Fixture {
        _dir: TempDir,
        home: PathBuf,
        config_dir: PathBuf,
        repo: PathBuf,
    }

    impl Fixture {
        /// `<repo>` in `user_config` expands to the fixture repo's canonical path.
        fn build(user_config: &str) -> Self {
            let dir = tempfile::tempdir().expect("tempdir");
            let root = dunce::canonicalize(dir.path()).expect("canonical tempdir");
            let home = root.join("home");
            let config_dir = root.join("config");
            let repo = root.join("repo");
            std::fs::create_dir_all(&home).expect("create home");
            std::fs::create_dir_all(config_dir.join("jj")).expect("create config dir");
            std::fs::write(
                config_dir.join("jj").join("config.toml"),
                user_config.replace("<repo>", &repo.to_string_lossy()),
            )
            .expect("write user config");
            jj_test::init_colocated(&repo);
            Self {
                _dir: dir,
                home,
                config_dir,
                repo,
            }
        }

        fn settings(&self) -> UserSettings {
            let env = ConfigEnv::new(
                Some(self.home.clone()),
                Some(self.config_dir.clone()),
                None,
                "test-host".to_owned(),
                HashMap::new(),
            );
            let loader = DefaultWorkspaceLoaderFactory
                .create(&self.repo)
                .expect("workspace loader");
            env.settings_for_workspace(loader.as_ref())
                .expect("resolve settings")
        }
    }

    #[test]
    fn scoped_user_config_resolves_against_the_loaded_repo() {
        let fixture = Fixture::build(include_str!("testdata/scoped_user_config.toml"));

        assert_eq!(fixture.settings().user_email(), "work@example.com");
    }

    #[cfg(unix)]
    #[test]
    fn repo_config_overrides_user_config() {
        let fixture = Fixture::build("user.name = \"User Config\"\n");
        let args = ["config", "set", "--repo", "user.name", "Repo Config"];
        let mut command = std::process::Command::new("jj");
        command
            .arg("-R")
            .arg(&fixture.repo)
            .args(args)
            .env("HOME", &fixture.home)
            .env("XDG_CONFIG_HOME", &fixture.config_dir)
            .env_remove("JJ_CONFIG");
        jj_test::run_command("jj", &args.map(String::from), &mut command);

        assert_eq!(fixture.settings().user_name(), "Repo Config");
    }

    #[test]
    fn user_config_path_prefers_an_existing_path_then_jj_config_then_the_default_location() {
        let fixture = Fixture::build("");
        let env = |environment: HashMap<String, String>| {
            ConfigEnv::new(
                Some(fixture.home.clone()),
                Some(fixture.config_dir.clone()),
                None,
                "test-host".to_owned(),
                environment,
            )
        };
        let existing = fixture.config_dir.join("jj").join("config.toml");
        assert_eq!(
            env(HashMap::new()).user_config_path(),
            Some(existing.clone())
        );

        std::fs::remove_file(&existing).expect("remove user config");
        assert_eq!(env(HashMap::new()).user_config_path(), Some(existing));

        let jj_config = |path: &PathBuf| {
            env(HashMap::from([(
                "JJ_CONFIG".to_owned(),
                path.to_string_lossy().into_owned(),
            )]))
        };
        let named = fixture.home.join("elsewhere.toml");
        assert_eq!(jj_config(&named).user_config_path(), Some(named));
        assert_eq!(
            jj_config(&fixture.home).user_config_path(),
            Some(fixture.home.clone()),
            "a JJ_CONFIG directory of TOML files is the user config"
        );
    }
}
