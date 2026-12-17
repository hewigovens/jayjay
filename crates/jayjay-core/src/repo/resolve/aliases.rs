use std::sync::Arc;

use jj_lib::config::ConfigGetResultExt;
use jj_lib::fileset::FilesetAliasesMap;
use jj_lib::repo::ReadonlyRepo;
use jj_lib::revset::RevsetAliasesMap;
use jj_lib::settings::UserSettings;

use super::super::Repo;
use crate::revset::RevsetName;
use crate::types::*;

const REVSET_ALIASES: &str = "revset-aliases";
const FILESET_ALIASES: &str = "fileset-aliases";

/// Alias tables parsed from one repo snapshot's settings.
pub(crate) struct AliasMaps {
    pub(crate) revsets: RevsetAliasesMap,
    pub(crate) filesets: FilesetAliasesMap,
}

struct AliasConfig {
    definition: String,
    doc: Option<String>,
}

impl Repo {
    /// The aliases this config defines, under the names the revset parser accepts them by.
    pub(crate) fn revset_aliases(&self) -> Vec<RevsetName> {
        let Ok(aliases) = self.alias_maps(&self.get_repo()) else {
            return Vec::new();
        };
        Self::alias_names(&aliases.revsets)
    }

    pub(crate) fn alias_names(aliases: &RevsetAliasesMap) -> Vec<RevsetName> {
        aliases
            .function_names()
            .map(RevsetName::called)
            .chain(aliases.symbol_names().map(RevsetName::bare))
            .collect()
    }

    pub(crate) fn alias_maps(&self, repo: &Arc<ReadonlyRepo>) -> JayResult<Arc<AliasMaps>> {
        self.alias_maps_cache.get_or_try_init(repo, || {
            let settings = repo.settings();
            Ok(AliasMaps {
                revsets: Self::revset_aliases_map(settings)?,
                filesets: self.fileset_aliases_map(settings)?,
            })
        })
    }

    pub(crate) fn revset_aliases_map(settings: &UserSettings) -> JayResult<RevsetAliasesMap> {
        let mut aliases_map = RevsetAliasesMap::new();
        for name in settings.table_keys(REVSET_ALIASES) {
            let alias = Self::load_alias_config(settings, REVSET_ALIASES, name)?;
            Self::insert_revset_alias(&mut aliases_map, name, alias.definition, alias.doc)?;
        }
        Ok(aliases_map)
    }

    pub(crate) fn fileset_aliases_map(
        &self,
        settings: &UserSettings,
    ) -> JayResult<FilesetAliasesMap> {
        let mut aliases_map = FilesetAliasesMap::new();
        for name in settings.table_keys(FILESET_ALIASES) {
            let alias = Self::load_alias_config(settings, FILESET_ALIASES, name)?;
            Self::insert_fileset_alias(&mut aliases_map, name, alias.definition, alias.doc)?;
        }
        Ok(aliases_map)
    }

    fn load_alias_config(
        settings: &UserSettings,
        table: &str,
        name: &str,
    ) -> JayResult<AliasConfig> {
        match settings.get_string([table, name]) {
            Ok(definition) => Ok(AliasConfig {
                definition,
                doc: None,
            }),
            Err(value_error) => {
                let definition = settings.get_string([table, name, "definition"]).map_err(|e| {
                    JayError::internal(format_args!(
                        "load {table} {name}: {value_error}; load {table} {name}.definition: {e}"
                    ))
                })?;
                let doc = settings
                    .get_string([table, name, "doc"])
                    .optional()
                    .map_err(|e| {
                        JayError::internal(format_args!("load {table} {name}.doc: {e}"))
                    })?;
                Ok(AliasConfig { definition, doc })
            }
        }
    }

    fn insert_revset_alias(
        aliases_map: &mut RevsetAliasesMap,
        name: &str,
        definition: String,
        doc: Option<String>,
    ) -> JayResult<()> {
        aliases_map
            .insert(name, definition, doc)
            .map_err(|e| JayError::internal(format_args!("parse revset alias {name}: {e}")))
    }

    fn insert_fileset_alias(
        aliases_map: &mut FilesetAliasesMap,
        name: &str,
        definition: String,
        doc: Option<String>,
    ) -> JayResult<()> {
        aliases_map
            .insert(name, definition, doc)
            .map_err(|e| JayError::internal(format_args!("parse fileset alias {name}: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use jj_lib::config::{ConfigLayer, ConfigSource, StackedConfig};

    use super::*;

    fn settings_with_config(text: &str) -> UserSettings {
        let mut config = StackedConfig::with_defaults();
        config.add_layer(ConfigLayer::parse(ConfigSource::User, text).expect("parse config"));
        UserSettings::from_config_and_home_dir(config, None).expect("build user settings")
    }

    #[test]
    fn load_alias_config_reads_table_definition_and_doc() {
        let settings = settings_with_config(
            r#"
user.name = "Test User"
user.email = "test@example.com"

[revset-aliases."current_with_doc()"]
definition = "@"
doc = "Current working-copy change"
"#,
        );

        let alias =
            Repo::load_alias_config(&settings, REVSET_ALIASES, "current_with_doc()").unwrap();

        assert_eq!(alias.definition, "@");
        assert_eq!(alias.doc.as_deref(), Some("Current working-copy change"));
    }
}
