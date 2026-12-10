use std::path::Path;

mod model;

use gpui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, rgb,
};
use jayjay_core::{JjConfigEntry, JjConfigSection, UserIdentity};
use jayjay_i18n::{common, settings};

use super::SettingsView;
use super::search::SettingsItem;
use super::shared::{
    DETAIL_FONT_SIZE, detail_row, feedback_copy_icon_button, form_group, form_section,
    row_container,
};
use crate::app::fonts::CodeText as _;
use crate::app::theme::{Theme, ui_size};
use crate::ui::icons::glyph;
use crate::ui::loading::loading_label;
use crate::ui::primitives::button;
use crate::windows::identity_dialog::IdentityDialog;

const CONFIG_PATH_COPY_ID: &str = "jj-config-copy-path";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct JjConfigSnapshot(model::JjConfigSnapshot);

pub(super) fn load_jj_config_snapshot() -> JjConfigSnapshot {
    JjConfigSnapshot(model::load_jj_config_snapshot())
}

impl SettingsView {
    /// Snapshot injection seam for component tests; an in-flight config load will preserve it.
    pub fn set_jj_config_path(&mut self, path: String, cx: &mut Context<Self>) {
        self.jj_config = Some(JjConfigSnapshot(model::JjConfigSnapshot {
            path,
            exists: true,
            sections: Vec::new(),
            error: None,
        }));
        self.jj_config_loading = false;
        cx.notify();
    }
}

pub(super) fn jujutsu_section(
    identity: Option<&UserIdentity>,
    snapshot: Option<&JjConfigSnapshot>,
    loading: bool,
    recently_copied: Option<&SharedString>,
    t: &Theme,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let mut root = div()
        .debug_selector(|| "settings-jujutsu-section".to_owned())
        .flex()
        .flex_col()
        .w_full()
        .gap(ui_size(24.));

    if loading {
        return root
            .child(
                loading_label(settings::loading_config(), t)
                    .debug_selector(|| "jj-config-status".to_owned())
                    .py(ui_size(8.)),
            )
            .into_any_element();
    }
    let Some(snapshot) = snapshot else {
        return root
            .child(status_message(&settings::config_not_loaded(), t))
            .into_any_element();
    };
    let snapshot = &snapshot.0;
    root = root.child(form_section(
        SettingsItem::Identity.label(t),
        [identity_row(identity, t, cx)],
        t,
    ));

    // The path row stays above a load error, so a config that fails to parse can still be opened for repair; a missing config has nothing to open.
    if snapshot.exists && !snapshot.path.is_empty() {
        root = root.child(form_group(
            [config_path_row(
                &snapshot.path,
                recently_copied.is_some_and(|id| id.as_ref() == CONFIG_PATH_COPY_ID),
                t,
                cx,
            )],
            t,
        ));
    }
    if let Some(error) = snapshot.error.as_ref() {
        return root
            .child(status_message(error.as_str(), t))
            .into_any_element();
    }
    for section in &snapshot.sections {
        root = root.child(config_section(section, t));
    }
    root.into_any_element()
}

fn identity_row(
    identity: Option<&UserIdentity>,
    t: &Theme,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let selector = identity.map_or_else(
        || "identity-status-unset".to_owned(),
        |identity| format!("identity-status-{identity}"),
    );
    let (status, color, action) = match identity {
        Some(identity) => (identity.to_string(), t.fg, common::edit_ellipsis()),
        None => (
            settings::identity_not_set_up(),
            t.fg_dim,
            common::set_up_ellipsis(),
        ),
    };
    row_container()
        .child(
            div()
                .debug_selector(move || selector.clone())
                .flex_1()
                .truncate()
                .text_color(rgb(color))
                .child(SharedString::from(status)),
        )
        .child(
            button("identity-set-up", action, t, false)
                .debug_selector(|| "identity-set-up".to_owned())
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                    IdentityDialog::open(cx, |view: &mut SettingsView, _, cx| {
                        view.jj_config = None;
                        view.ensure_jj_config_loaded(cx);
                    });
                })),
        )
        .into_any_element()
}

fn config_path_row(
    path: &str,
    copied: bool,
    t: &Theme,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    row_container()
        .debug_selector(|| "jj-config-path-row".to_owned())
        .py(ui_size(6.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .code_font()
                .text_size(ui_size(DETAIL_FONT_SIZE))
                .text_color(rgb(t.fg_dim))
                .child(SharedString::from(path.to_owned())),
        )
        .child(open_button(path.to_owned(), t))
        .child(feedback_copy_icon_button(
            CONFIG_PATH_COPY_ID,
            path.to_owned(),
            copied,
            t,
            cx,
        ))
        .into_any_element()
}

fn config_section(section: &JjConfigSection, t: &Theme) -> AnyElement {
    form_section(
        SharedString::from(section.name.clone()),
        section.entries.iter().map(|entry| config_row(entry, t)),
        t,
    )
    .into_any_element()
}

fn config_row(entry: &JjConfigEntry, t: &Theme) -> AnyElement {
    detail_row(
        entry_icon(&entry.key),
        SharedString::from(entry.key.clone()),
        SharedString::from(entry.value.clone()),
        t.fg_dim,
        t,
    )
    .debug_selector(|| "jj-config-row".to_owned())
    .into_any_element()
}

fn status_message(message: &str, t: &Theme) -> AnyElement {
    div()
        .debug_selector(|| "jj-config-status".to_owned())
        .w_full()
        .px(ui_size(8.))
        .py(ui_size(8.))
        .rounded_sm()
        .bg(rgb(t.row_alt_bg))
        .text_size(ui_size(12.))
        .text_color(rgb(t.fg_dim))
        .child(SharedString::from(message.to_owned()))
        .into_any_element()
}

fn open_button(path: String, t: &Theme) -> AnyElement {
    div()
        .id(SharedString::from("jj-config-open"))
        .px(ui_size(10.))
        .py(ui_size(4.))
        .rounded_md()
        .bg(rgb(t.toggle_inactive_bg))
        .text_size(ui_size(11.))
        .text_color(rgb(t.toggle_inactive_fg))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(t.row_alt_bg)))
        .on_click(move |_: &ClickEvent, _, cx: &mut App| {
            let cwd = Path::new(&path)
                .parent()
                .and_then(Path::to_str)
                .unwrap_or(".");
            if !crate::app::tools::open_in_editor(cwd, &path, None, cx) {
                crate::app::links::open_url(cx, &format!("file://{path}"));
            }
        })
        .child(common::open())
        .into_any_element()
}

fn entry_icon(key: &str) -> &'static str {
    match key {
        "name" => glyph::INFO,
        "email" => glyph::TAG,
        "hostname" => glyph::TERMINAL,
        "username" => glyph::INFO,
        "backend" => glyph::PACKAGE,
        "behavior" => glyph::PENCIL,
        "key" => glyph::GEAR,
        _ if key.contains("command") => glyph::TERMINAL,
        _ if key.contains("pattern") => glyph::SEARCH,
        _ if key.contains("sign") => glyph::PENCIL,
        _ => glyph::GEAR,
    }
}
