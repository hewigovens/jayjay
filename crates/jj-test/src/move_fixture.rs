use std::fs;
use std::path::PathBuf;

use jayjay_core::Repo;
use tempfile::TempDir;

use crate::cmd::run_jj_in;
use crate::repo::{find_change, init_jj_repo};

/// Where the `dest` change sits relative to `source`.
#[derive(Clone, Copy, Debug)]
pub enum DestinationPlacement {
    Ancestor,
    Descendant,
    Unrelated,
}

impl DestinationPlacement {
    pub const ALL: [Self; 3] = [Self::Ancestor, Self::Descendant, Self::Unrelated];
}

/// Changes described `source` and `dest` above the initial change, each holding the given files, with an empty working copy on top so neither is `@`.
pub struct MoveFixture {
    _tmp: TempDir,
    pub path: PathBuf,
    pub repo: Repo,
    pub source: String,
    pub dest: String,
}

impl MoveFixture {
    pub fn build(
        placement: DestinationPlacement,
        source_files: &[(&str, &str)],
        dest_files: &[(&str, &str)],
    ) -> Self {
        let tmp = init_jj_repo();
        let path = tmp.path().join("repo");
        let source = ("source", source_files);
        let dest = ("dest", dest_files);
        let (lower, upper) = match placement {
            DestinationPlacement::Ancestor => (dest, source),
            DestinationPlacement::Descendant | DestinationPlacement::Unrelated => (source, dest),
        };
        let upper_parent = match placement {
            DestinationPlacement::Unrelated => "@-",
            DestinationPlacement::Ancestor | DestinationPlacement::Descendant => "@",
        };
        for ((description, files), parent) in [(lower, "@"), (upper, upper_parent)] {
            run_jj_in(&path, &["new", parent, "-m", description]);
            for (name, contents) in files {
                fs::write(path.join(name), contents).expect("write fixture file");
            }
        }
        run_jj_in(&path, &["new"]);
        let repo = Repo::open(&path).expect("open repo");
        let source = find_change(&repo, "source").change_id.id;
        let dest = find_change(&repo, "dest").change_id.id;
        Self {
            _tmp: tmp,
            path,
            repo,
            source,
            dest,
        }
    }
}
