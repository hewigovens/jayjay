use gpui::{
    AnyElement, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, Styled, div, rgb,
};
use jayjay_core::BookmarkInfo;

use super::entry::BookmarkPickerEntry;
use crate::app::theme::{Theme, ui_size};
use crate::repo::window::RepoWindow;
use crate::repo::window::context_menu::{ContextAction, ContextMenuItem};
use crate::repo::window::picker::{PickerSection, row, sections_by_best_match};
use crate::ui::icons::{self, glyph};
use crate::ui::primitives::HelpTag;

pub(super) fn bookmark_sections(
    query: &str,
    remote_expanded: bool,
    bookmarks: &[BookmarkInfo],
) -> Vec<PickerSection<BookmarkPickerEntry>> {
    let browsing = query.trim().is_empty();
    let (mut tracked, mut local): (Vec<_>, Vec<_>) = bookmarks
        .iter()
        .filter(|bookmark| !bookmark.is_deleted && bookmark.has_local_target)
        .map(|bookmark| BookmarkPickerEntry {
            bookmark: bookmark.clone(),
            remote: None,
        })
        .partition(|entry| entry.bookmark.is_tracking_remote);
    let mut remote: Vec<_> = bookmarks
        .iter()
        .filter(|bookmark| !bookmark.has_local_target)
        .flat_map(|bookmark| {
            bookmark
                .available_remotes
                .iter()
                .filter(|remote| !bookmark.tracked_remotes.contains(remote))
                .map(|remote| BookmarkPickerEntry {
                    bookmark: bookmark.clone(),
                    remote: Some(remote.clone()),
                })
        })
        .collect();
    for entries in [&mut tracked, &mut local, &mut remote] {
        entries.sort_by_cached_key(|entry| entry.label().to_lowercase());
    }
    sections_by_best_match(
        [
            (
                "bookmark-picker-tracked",
                jayjay_i18n::repo::tracked(),
                tracked,
                false,
            ),
            (
                "bookmark-picker-local",
                jayjay_i18n::repo::local_only(),
                local,
                false,
            ),
            (
                "bookmark-picker-remote",
                jayjay_i18n::repo::remote_only(),
                remote,
                browsing,
            ),
        ]
        .into_iter()
        .filter_map(|(id, title, rows, collapsible)| {
            let section = PickerSection::filtered(id, Some(title.into()), rows, query, |entry| {
                let bookmark = &entry.bookmark;
                if entry.remote.is_some() {
                    return entry.label();
                }
                format!(
                    "{} {} {}",
                    bookmark.name,
                    bookmark.tracked_remotes.join(" "),
                    bookmark.available_remotes.join(" ")
                )
            })?;
            Some(if collapsible {
                section.collapsible(remote_expanded, RepoWindow::toggle_remote_bookmarks)
            } else {
                section
            })
        }),
    )
}

pub(super) fn bookmark_row(
    entry: BookmarkPickerEntry,
    selected: bool,
    t: &Theme,
    view: &Entity<RepoWindow>,
) -> AnyElement {
    let bookmark = &entry.bookmark;
    let caption = if entry.remote.is_some() {
        None
    } else {
        bookmark_caption(bookmark)
    };
    let height = if caption.is_some() { 38. } else { 28. };
    let label = entry.label();
    let target = entry.target();
    let context_target = target.clone();
    let click_view = view.clone();
    let context_view = view.clone();
    let context_bookmark = bookmark.clone();
    let remote = entry.remote.clone();
    row(entry.id(), selected, height, t)
        .cursor_pointer()
        .help(label.clone())
        .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            if let Some(target) = &target {
                click_view.update(cx, |view, cx| view.reveal_bookmark(target, cx));
            }
        })
        .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
            let anchor = event.position;
            let bookmark = context_bookmark.clone();
            context_view.update(cx, |view, cx| {
                let mut items: Vec<_> = context_target
                    .iter()
                    .map(|target| {
                        ContextMenuItem::new(
                            jayjay_i18n::repo::filter_by_this_bookmark(),
                            glyph::FILTER,
                            ContextAction::FilterRevset(target.revset.clone().into()),
                        )
                    })
                    .collect();
                if let Some(remote) = &remote {
                    items.push(ContextMenuItem::new(
                        jayjay_i18n::repo::track_remote_bookmark(&bookmark.name, remote),
                        glyph::GIT_BRANCH,
                        ContextAction::TrackBookmark {
                            name: bookmark.name.clone(),
                            remote: remote.clone(),
                        },
                    ));
                } else {
                    items.extend(view.build_bookmark_menu(&bookmark.name, None, cx));
                }
                view.open_context_menu(anchor, items, cx);
            });
        })
        .child(
            div()
                .flex()
                .min_w_0()
                .flex_1()
                .flex_col()
                .gap(ui_size(1.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .gap(ui_size(6.))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(ui_size(13.))
                                .child(SharedString::from(label)),
                        )
                        .child(if bookmark.is_tracking_remote || entry.remote.is_some() {
                            icons::icon(glyph::CLOUD, 11., t.fg_dim)
                        } else {
                            icons::icon(glyph::CLOUD_OFF, 11., t.fg_faint)
                        }),
                )
                .children(caption.map(|caption| {
                    div()
                        .truncate()
                        .text_size(ui_size(10.))
                        .text_color(rgb(t.fg_dim))
                        .child(caption)
                })),
        )
        .into_any_element()
}

fn bookmark_caption(bookmark: &BookmarkInfo) -> Option<String> {
    if !bookmark.tracked_remotes.is_empty() {
        return Some(
            bookmark
                .tracked_remotes
                .iter()
                .map(|remote| format!("@{remote}"))
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    (!bookmark.available_remotes.is_empty()).then(|| {
        jayjay_i18n::repo::remote_available(
            &bookmark
                .available_remotes
                .iter()
                .map(|remote| format!("@{remote}"))
                .collect::<Vec<_>>()
                .join(", "),
        )
    })
}

#[cfg(test)]
mod tests {
    use jayjay_core::mock::bookmark_info;
    use jayjay_core::{BookmarkInfo, bookmark_filter_revset};

    use super::super::entry::BookmarkPickerEntry;
    use super::bookmark_sections;
    use crate::repo::window::picker::{PickerSection, picker_actions};

    fn picker_revsets(sections: &[PickerSection<BookmarkPickerEntry>]) -> Vec<(String, usize)> {
        picker_actions(sections)
            .into_iter()
            .map(|(target, index)| (target.revset, index))
            .collect()
    }

    fn bookmark(name: &str, tracking: bool) -> BookmarkInfo {
        BookmarkInfo {
            is_tracking_remote: tracking,
            tracked_remotes: tracking.then(|| "origin".to_owned()).into_iter().collect(),
            ..bookmark_info(name)
        }
    }

    #[test]
    fn sections_keep_tracked_and_local_only_bookmarks_separate() {
        let sections = bookmark_sections(
            "",
            false,
            &[bookmark("local", false), bookmark("tracked", true)],
        );

        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title.as_deref(), Some("Tracked"));
        assert_eq!(sections[0].rows[0].bookmark.name, "tracked");
        assert_eq!(sections[1].title.as_deref(), Some("Local Only"));
        assert_eq!(sections[1].rows[0].bookmark.name, "local");
        assert_eq!(
            picker_revsets(&sections),
            vec![
                (bookmark_filter_revset("tracked", None), 1),
                (bookmark_filter_revset("local", None), 3)
            ]
        );
    }

    #[test]
    fn collapsed_remote_rows_show_once_expanded_or_matched() {
        let mut remote = bookmark("odd&name", false);
        remote.has_local_target = false;
        remote.available_remotes = vec!["upstream".to_owned(), "origin".to_owned()];
        let bookmarks = [bookmark("local", false), remote];
        let collapsed = &bookmark_sections("", false, &bookmarks)[1];
        assert_eq!(collapsed.title.as_deref(), Some("Remote Only"));
        assert!(collapsed.rows.is_empty());
        assert_eq!(collapsed.disclosure.map(|d| d.count), Some(2));
        let sections = bookmark_sections("", true, &bookmarks);
        assert_eq!(
            sections[1]
                .rows
                .iter()
                .map(|row| row.label())
                .collect::<Vec<_>>(),
            ["odd&name@origin", "odd&name@upstream"]
        );
        let sections = bookmark_sections("upstream", false, &bookmarks);
        assert_eq!(
            picker_revsets(&sections),
            [(bookmark_filter_revset("odd&name", Some("upstream")), 1)]
        );
    }

    #[test]
    fn deleted_bookmark_keeps_its_untracked_remote() {
        let mut remote = bookmark("feature", true);
        remote.has_local_target = false;
        remote.is_deleted = true;
        remote.available_remotes = vec!["origin".to_owned(), "upstream".to_owned()];
        let sections = bookmark_sections("", true, &[remote.clone()]);
        let labels: Vec<_> = sections
            .iter()
            .flat_map(|section| &section.rows)
            .map(|row| row.label())
            .collect();
        assert_eq!(labels, ["feature@upstream"]);

        remote.tracked_remotes.push("upstream".to_owned());
        assert!(bookmark_sections("", true, &[remote]).is_empty());
    }

    #[test]
    fn remote_row_identity_does_not_depend_on_its_display_label() {
        let remote_only = |name: &str, remote: &str| super::BookmarkPickerEntry {
            bookmark: BookmarkInfo {
                has_local_target: false,
                available_remotes: vec![remote.to_owned()],
                ..bookmark(name, false)
            },
            remote: Some(remote.to_owned()),
        };
        let first = remote_only("a@b", "c");
        let second = remote_only("a", "b@c");
        assert_eq!(first.label(), second.label());
        assert_ne!(first.id(), second.id());
        assert_ne!(first.target(), second.target());
    }
}
