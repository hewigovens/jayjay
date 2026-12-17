use std::collections::HashMap;
use std::sync::Arc;

use jj_lib::fileset::FilesetAliasesMap;
use jj_lib::git::REMOTE_NAME_FOR_LOCAL_GIT_REPO;
use jj_lib::revset::{
    self, RevsetAliasesMap, RevsetDiagnostics, RevsetExtensions, RevsetParseContext,
    RevsetParseError, UserRevsetExpression,
};

use super::super::Repo;

impl Repo {
    /// Parse `expression` with this workspace as `@`.
    pub(crate) fn parse_revset(
        &self,
        aliases_map: &RevsetAliasesMap,
        fileset_aliases_map: &FilesetAliasesMap,
        user_email: &str,
        expression: &str,
    ) -> Result<Arc<UserRevsetExpression>, RevsetParseError> {
        let extensions = RevsetExtensions::new();
        let path_converter = self.path_converter();
        let context = RevsetParseContext {
            aliases_map,
            local_variables: HashMap::new(),
            user_email,
            current_time: jiff::ZonedDateTime::now(),
            default_ignored_remote: Some(REMOTE_NAME_FOR_LOCAL_GIT_REPO),
            fileset_aliases_map,
            extensions: &extensions,
            workspace: Some(self.revset_workspace_context(&path_converter)),
        };
        revset::parse(&mut RevsetDiagnostics::new(), expression, &context)
    }
}
