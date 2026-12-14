use crate::app::config::AppConfig;
use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, rgb};
use jayjay_i18n::settings;

use super::search::SettingsItem;
use super::shared::toggle_field;
use crate::app::theme::{Theme, ui_size};
use crate::ui::form::form_section;
use crate::ui::icons::glyph;

pub(super) fn workflow_section(cfg: &AppConfig, t: &Theme) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(ui_size(24.))
        .child(form_section(
            settings::confirmations(),
            [
                toggle_field(
                    glyph::TRASH,
                    SettingsItem::ConfirmAbandon.label(t),
                    !cfg.features.skip_abandon_confirmation,
                    |c| c.features.skip_abandon_confirmation ^= true,
                    "workflow-confirm-abandon",
                    t,
                ),
                toggle_field(
                    glyph::FOLDER_MINUS,
                    SettingsItem::ConfirmWorkspaceDelete.label(t),
                    !cfg.features.skip_workspace_delete_confirmation,
                    |c| c.features.skip_workspace_delete_confirmation ^= true,
                    "workflow-confirm-workspace-delete",
                    t,
                ),
                toggle_field(
                    glyph::APP_WINDOW,
                    SettingsItem::ConfirmDragRebase.label(t),
                    cfg.features.confirm_drag_rebase,
                    |c| c.features.confirm_drag_rebase ^= true,
                    "workflow-confirm-rebase",
                    t,
                ),
            ],
            t,
        ))
        .child(
            form_section(
                settings::repository_windows(),
                [toggle_field(
                    glyph::COLUMNS,
                    SettingsItem::RepoTabs.label(t),
                    cfg.layout.repo_tabs,
                    |c| c.layout.repo_tabs ^= true,
                    "workflow-repo-tabs",
                    t,
                )],
                t,
            )
            .child(
                div()
                    .px(ui_size(12.))
                    .text_size(ui_size(11.))
                    .text_color(rgb(t.fg_dim))
                    .child(settings::repo_tabs_detail()),
            ),
        )
        .child(
            form_section(
                settings::remotes(),
                [toggle_field(
                    glyph::CLOUD,
                    SettingsItem::CheckRemoteUpdates.label(t),
                    cfg.features.check_remote_updates,
                    |c| c.features.check_remote_updates ^= true,
                    "workflow-check-remote-updates",
                    t,
                )],
                t,
            )
            .child(
                div()
                    .px(ui_size(12.))
                    .text_size(ui_size(11.))
                    .text_color(rgb(t.fg_dim))
                    .child(settings::check_remote_updates_detail()),
            ),
        )
        .into_any_element()
}
