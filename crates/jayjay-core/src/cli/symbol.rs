use std::fmt::Write as _;
use std::path::Path;

use clap::Parser;

use crate::repo::Repo;
use crate::{JayError, JayResult, SymbolLocation};

/// Find where a change's files define and use a name; lines the change adds are marked `+` and listed first
#[derive(Parser)]
#[command(disable_version_flag = true)]
pub(super) struct SymbolCommand {
    /// Name to look up, optionally qualified: `load`, `Store::load`, or `Store.load`
    name: String,

    /// The change whose files to search
    #[arg(short, long, default_value = "@", allow_hyphen_values = true)]
    revision: String,

    /// File the name was read in, relative to the repository root; limits the search to its language and lists nearer files first
    #[arg(long, allow_hyphen_values = true)]
    from: Option<String>,

    /// Path to the jj repository (default: current directory)
    #[arg(long, default_value = ".", allow_hyphen_values = true)]
    repo: String,
}

impl SymbolCommand {
    pub(super) fn run(&self) -> JayResult<String> {
        let repo = Repo::open(Path::new(&self.repo))?;
        repo.refresh_working_copy()?;
        let found = repo.find_symbol(&self.revision, &self.name, self.from.as_deref())?;
        if found.definitions.is_empty() && found.references.is_empty() {
            return Err(JayError::internal(format!("{} was not found", self.name)));
        }
        let mut output = String::new();
        for (title, locations) in [
            ("Definitions", &found.definitions),
            ("References", &found.references),
        ] {
            let _ = writeln!(output, "{title} ({})", locations.len());
            for location in locations {
                let _ = writeln!(output, "{}", describe(location));
            }
        }
        Ok(output)
    }
}

fn describe(location: &SymbolLocation) -> String {
    let SymbolLocation {
        path, line, text, ..
    } = location;
    let marker = if location.is_added { '+' } else { ' ' };
    let label = location.kind.map_or_else(String::new, |kind| {
        let container = location.container.as_deref();
        let container = container.map_or_else(String::new, |name| format!(" in {name}"));
        format!("[{}{container}] ", kind.label())
    });
    format!("{marker} {path}:{line}: {label}{text}")
}
