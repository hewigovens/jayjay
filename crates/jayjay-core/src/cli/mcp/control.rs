use crate::JayResult;
use crate::app_control::AppControl;

pub(super) fn navigate(
    repo: Option<&str>,
    revset: Option<&str>,
    change: Option<&str>,
    file: Option<&str>,
) -> JayResult<String> {
    AppControl::new()?.navigate(repo, revset, change, file)
}

pub(super) fn selection(repo: Option<&str>) -> JayResult<String> {
    AppControl::new()?.selection(repo)
}

pub(super) fn show_overview(repo: &str, filter: &str, change: Option<&str>) -> JayResult<String> {
    AppControl::new()?.show_overview(repo, filter, change)
}
