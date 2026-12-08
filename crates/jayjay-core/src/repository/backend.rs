use std::path::Path;

#[cfg(feature = "jj-server")]
use crate::server_workspace::ServerWorkspace;
use crate::ssh::{RemoteLocation, RemoteRepo};
use crate::{JayResult, repo};

pub(super) enum Backend {
    Local(Box<repo::Repo>),
    Remote(RemoteRepo),
    #[cfg(feature = "jj-server")]
    Server(Box<ServerWorkspace>),
}

impl Backend {
    pub(super) fn open(path: &Path) -> JayResult<Self> {
        Ok(match RemoteLocation::parse(&path.to_string_lossy())? {
            Some(location) => Self::Remote(RemoteRepo::open(location)?),
            #[cfg(feature = "jj-server")]
            None if let Some(root) = repo::enclosing_workspace_root(path)
                && let Some(store) = repo::workspace_path::server_store(&root) =>
            {
                Self::Server(Box::new(ServerWorkspace::open(root, store)?))
            }
            None => Self::Local(Box::new(repo::Repo::open(path)?)),
        })
    }
}

// Discard the server arm before name resolution in builds without the optional backend.
macro_rules! match_backend {
    ($backend:expr, Local($local:pat) => $local_expr:expr, Remote($remote:pat) => $remote_expr:expr, Server($server:pat) => $server_expr:expr $(,)?) => {
        match $backend {
            $crate::repository::backend::Backend::Local($local) => $local_expr,
            $crate::repository::backend::Backend::Remote($remote) => $remote_expr,
            #[cfg(feature = "jj-server")]
            $crate::repository::backend::Backend::Server($server) => $server_expr,
        }
    };
}
pub(super) use match_backend;
