use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use crate::harness::{
    ever, install_test_globals, load_selected_change_files, open_repo, rendered_height,
    select_file, selector, settle_visual, zoom_to_max,
};
use gpui::{ImageSource, Modifiers, TestAppContext, VisualContext, VisualTestContext, px, size};
use jayjay_core::{DiffPreview, DiffProjectionMode, HunkType};
use jayjay_gpui::app::{
    actions::{ToggleIgnoreWhitespace, ToggleSideBySideDiff},
    config, fonts, menus,
};
use jayjay_gpui::repo::RepoWindow;
use jj_test::{FormatFixture, LinearFixture, run_jj_in};

#[gpui::test]
fn zoom_updates_rendered_review_surface_metrics(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo_with_selected_file(cx, "README.md");
    select_change_by_description(&view, cx, "add hello");
    let dag_selector = view.read_with(cx, |view, cx| {
        let commit_id = &view
            .view_model()
            .read(cx)
            .selected_change()
            .expect("selected change")
            .commit_id
            .id;
        selector(format!("dag-change-{commit_id}"))
    });
    let surfaces = [
        ("diff row", "diff-content-row-0"),
        ("DAG row", dag_selector),
        ("file row", "file-row-0"),
        ("detail metadata", "detail-metadata"),
        ("description", "description-title"),
    ];
    let before = surfaces.map(|(_, selector)| rendered_height(cx, selector));

    zoom_to_max(cx);

    let after = surfaces.map(|(_, selector)| rendered_height(cx, selector));
    for (((label, _), before), after) in surfaces.into_iter().zip(before).zip(after) {
        assert!(
            after > before,
            "zoom should increase rendered {label} height from {before:?}, got {after:?}"
        );
    }
}

#[gpui::test]
fn diff_header_keeps_medium_repo_paths_visible(cx: &mut TestAppContext) {
    let target = "shell/gpui/src/diff/diff_view/header.rs";
    let (_fixture, _view, cx) = open_repo_with_selected_file(cx, target);
    cx.simulate_resize(size(px(1440.), px(720.)));
    settle_visual(cx);

    let path_bounds = cx.debug_bounds("diff-file-path").expect("path bounds");
    let copy = cx.debug_bounds("diff-copy-path").expect("copy path button");
    let header = cx.debug_bounds("diff-header").expect("diff header");
    let advance = cx.cx.update(|cx| fonts::mono_advance(cx, px(13.)));
    let mono_estimate = f32::from(advance) * target.chars().count() as f32;
    let actual_width = f32::from(path_bounds.size.width);
    assert!(
        actual_width > mono_estimate * 0.5 && actual_width < mono_estimate * 1.05,
        "path header width {actual_width} should track the text, mono estimate {mono_estimate}"
    );
    assert!(
        header.right() - copy.right() > px(24.),
        "copy button should stay with the path instead of pinning to the header's trailing edge"
    );
}

#[gpui::test]
fn diff_header_copy_path_button_copies_selected_file_path(cx: &mut TestAppContext) {
    let target = "shell/gpui/src/repo/toolbar.rs";
    let (_fixture, _view, cx) = open_repo_with_selected_file(cx, target);

    let path = cx.debug_bounds("diff-file-path").expect("path bounds");
    let copy = cx.debug_bounds("diff-copy-path").expect("copy path button");
    let gap = copy.origin.x - (path.origin.x + path.size.width);
    assert!(
        gap <= px(8.),
        "copy button should sit next to the path, gap was {gap:?}"
    );

    cx.simulate_click(copy.center(), Modifiers::default());

    let copied = cx
        .read_from_clipboard()
        .and_then(|item| item.text())
        .expect("copy path should write text");
    assert_eq!(copied, target);
}

#[gpui::test]
fn diff_header_opens_working_copy_html_in_default_app(cx: &mut TestAppContext) {
    let target = "docs/preview page.html";
    let (_fixture, _view, cx) = open_repo_with_selected_file(cx, target);

    let button = cx
        .debug_bounds("open-html-external")
        .expect("html external-open button");
    let edit_file = cx
        .debug_bounds("edit-working-copy-file")
        .expect("edit file button");
    let gap = edit_file.origin.x - button.right();
    assert!(
        gap >= px(0.) && gap <= px(8.),
        "html external-open button should sit with the header actions, just before Edit File; gap was {gap:?}"
    );

    cx.simulate_click(button.center(), Modifiers::default());

    let opened = crate::harness::opened_url(cx).expect("html button should open a URL");
    assert!(opened.starts_with("file:///"), "{opened}");
    assert!(opened.ends_with("/docs/preview%20page.html"), "{opened}");
}

#[gpui::test]
fn empty_working_copy_description_shows_placeholder_and_expansion(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_repo_with_selected_file(cx, "README.md");

    view.read_with(cx, |view, cx| {
        let change = view
            .view_model()
            .read(cx)
            .selected_change()
            .expect("selected working copy");
        assert!(change.is_working_copy);
        assert!(change.description.trim().is_empty());
    });

    assert!(cx.debug_bounds("detail-description").is_some());
    assert!(
        cx.debug_bounds("description-empty").is_some(),
        "empty descriptions show the placeholder"
    );
    assert!(
        cx.debug_bounds("description-body").is_none(),
        "empty descriptions should not show placeholder body text"
    );
    assert!(
        cx.debug_bounds("description-expansion").is_some(),
        "the expansion toggle shows even for an empty description"
    );
    assert!(
        cx.debug_bounds("edit-description").is_none(),
        "the working copy is edited in the commit box, not the detail pane"
    );
}

#[gpui::test]
fn mutable_change_shows_description_pencil_and_header_edit_diff(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    install_test_globals(cx);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    settle_visual(cx);

    select_change_by_description(&view, cx, "add hello");

    let pencil = cx
        .debug_bounds("edit-description")
        .expect("edit pencil should show for a mutable, non-working-copy change");
    let edit_diff = cx
        .debug_bounds("edit-diff")
        .expect("Edit Diff affordance should show when the change has a diff to edit");
    let mode = cx.debug_bounds("toggle-mode").expect("mode toggle");
    let title = cx
        .debug_bounds("description-title")
        .expect("description title");
    let byline = cx.debug_bounds("detail-metadata").expect("change byline");
    assert_eq!(pencil.origin.x, title.right() + px(8.));
    for (label, action) in [("Edit Diff", edit_diff), ("layout toggle", mode)] {
        assert!(
            action.top() >= byline.top() && action.bottom() <= byline.bottom(),
            "{label} lives in the change byline, got {action:?} vs {byline:?}"
        );
    }
    assert!(
        edit_diff.origin.x > mode.origin.x,
        "Edit Diff should sit right of the view-mode toggle"
    );

    let expand = cx
        .debug_bounds("description-expansion")
        .expect("description expansion");
    cx.simulate_click(expand.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("detail-metadata-grid").is_some());
    for selector in ["toggle-mode", "edit-diff"] {
        assert!(
            cx.debug_bounds(selector).is_some(),
            "{selector} stays with the expanded description"
        );
    }
}

#[gpui::test]
fn empty_change_hides_edit_diff_button(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    // Push the empty change back into history so it's mutable but no longer the working copy, isolating the diff-emptiness gate from the working-copy gate.
    run_jj_in(&fixture.path, &["new", "-m", "empty change"]);
    run_jj_in(&fixture.path, &["new"]);
    install_test_globals(cx);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    settle_visual(cx);

    select_change_by_description(&view, cx, "empty change");

    assert!(
        cx.debug_bounds("edit-description").is_some(),
        "pencil should still show: the change is mutable and not the working copy"
    );
    assert!(
        cx.debug_bounds("edit-diff").is_none(),
        "Edit Diff should not appear for a change with no diff to edit"
    );
}

#[gpui::test]
fn binary_plist_projection_banner_is_inset(cx: &mut TestAppContext) {
    let (_fixture, _view, cx) = open_format_repo_with_selected_file(cx, FormatFixture::PLIST);

    let banner = cx
        .debug_bounds("projection-banner")
        .expect("binary plist projection banner");
    let gutter = cx.debug_bounds("diff-gutter").expect("text diff gutter");
    assert!(
        banner.origin.x > gutter.origin.x,
        "projection banner should be inset from the diff card edge"
    );
}

#[gpui::test]
fn projection_preview_button_toggles_processed_diff(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_format_repo_with_selected_file(cx, FormatFixture::CSV);

    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(
            vm.shown.projection.as_ref().map(|p| p.mode),
            Some(DiffProjectionMode::Raw)
        );
        assert_eq!(
            vm.shown.diff().map(|diff| diff.path.as_str()),
            Some(FormatFixture::CSV)
        );
    });
    let text_gutter_width = cx
        .debug_bounds("diff-gutter")
        .expect("raw projection text diff gutter")
        .size
        .width;

    let toggle = cx
        .debug_bounds("toggle-projection-preview")
        .expect("projection preview toggle");
    cx.simulate_click(toggle.center(), Modifiers::default());
    cx.run_until_parked();
    cx.cx.run_until_parked();
    let immediate_rich_gutter_width = cx
        .debug_bounds("rich-preview-gutter")
        .expect("projection preview should reserve its gutter while processed diff loads")
        .size
        .width;
    assert_eq!(
        immediate_rich_gutter_width, text_gutter_width,
        "projection rich preview should keep the same gutter width during mode switches"
    );
    settle_visual(cx);

    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(
            vm.shown.projection.as_ref().map(|p| p.mode),
            Some(DiffProjectionMode::Processed)
        );
        assert_eq!(
            vm.shown.diff().map(|diff| diff.path.as_str()),
            Some("data.csv.md")
        );
        assert!(vm.shown.markdown_preview.is_some());
    });
    assert!(cx.debug_bounds("markdown-preview-pane").is_some());
    let rich_gutter_width = cx
        .debug_bounds("rich-preview-gutter")
        .expect("projection rich preview gutter")
        .size
        .width;
    assert_eq!(
        rich_gutter_width, text_gutter_width,
        "projection rich preview should reserve the same gutter width as the text diff"
    );

    let toggle = cx
        .debug_bounds("toggle-projection-preview")
        .expect("projection preview toggle after activation");
    cx.simulate_click(toggle.center(), Modifiers::default());
    cx.run_until_parked();
    cx.cx.run_until_parked();
    let loading_or_text_gutter_width = cx
        .debug_bounds("diff-loading-gutter")
        .or_else(|| cx.debug_bounds("diff-gutter"))
        .expect("projection raw-mode handoff should keep a gutter")
        .size
        .width;
    assert_eq!(
        loading_or_text_gutter_width, text_gutter_width,
        "projection raw-mode handoff should keep the same gutter width"
    );
    settle_visual(cx);
    assert!(cx.debug_bounds("markdown-preview-pane").is_none());
}

#[gpui::test]
fn csv_projection_preview_uses_plain_table_chrome(cx: &mut TestAppContext) {
    let (_fixture, _view, cx) = open_format_repo_with_selected_file(cx, FormatFixture::CSV);
    let text_gutter_width = cx
        .debug_bounds("diff-gutter")
        .expect("raw csv text diff gutter")
        .size
        .width;

    let toggle = cx
        .debug_bounds("toggle-projection-preview")
        .expect("csv projection preview toggle");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);

    let pane = cx
        .debug_bounds("markdown-preview-pane")
        .expect("csv projection preview pane");
    let table = cx
        .debug_bounds("markdown-table-preview")
        .expect("csv projection should render a table");
    assert!(
        cx.debug_bounds("rich-preview-metadata").is_none(),
        "csv table preview should not show Markdown block metadata"
    );
    let rich_gutter_width = cx
        .debug_bounds("rich-preview-gutter")
        .expect("csv projection preview gutter")
        .size
        .width;
    assert_eq!(
        rich_gutter_width, text_gutter_width,
        "csv projection rich preview should reserve the same gutter width as the text diff"
    );
    assert!(
        f32::from(table.size.width) > f32::from(pane.size.width) * 0.7,
        "csv table should use the preview width instead of a compact Markdown table"
    );
}

#[gpui::test]
fn svg_preview_button_toggles_rendered_svg(cx: &mut TestAppContext) {
    let target = "assets/logo.svg";
    let svg = include_str!("../../assets/icons/collapse-vertical.svg");
    let (_fixture, view, cx) = open_repo_with_selected_file_content(cx, target, svg);

    let toggle = cx
        .debug_bounds("toggle-svg-preview")
        .expect("svg preview toggle");
    let edit_file = cx
        .debug_bounds("edit-working-copy-file")
        .expect("edit file button");
    let gap = edit_file.origin.x - toggle.right();
    assert!(
        gap >= px(0.) && gap <= px(8.),
        "svg preview button should sit with the header actions, just before Edit File; gap was {gap:?}"
    );

    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(
            vm.shown.svg_preview.as_ref().map(|p| p.new.as_deref()),
            Some(Some(svg))
        );
    });
    settle_visual(cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    settle_visual(cx);
    let pane = cx
        .debug_bounds("svg-preview-pane")
        .expect("SVG opens rendered");
    let image = cx.debug_bounds("svg-preview-image").expect("SVG image");
    assert!(
        image.size.width > px(0.) && image.size.width <= px(24.),
        "{image:?} in {pane:?}"
    );
    assert!(image.size.height > px(0.) && image.size.height <= px(24.));
    assert!(pane.contains(&image.origin) && pane.contains(&image.bottom_right()));

    let toggle = cx
        .debug_bounds("toggle-svg-preview")
        .expect("svg preview toggle after opening");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("svg-preview-pane").is_none());

    let toggle = cx
        .debug_bounds("toggle-svg-preview")
        .expect("svg preview toggle on source");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("svg-preview-pane").is_some());
}

#[gpui::test]
fn svg_that_cannot_render_stays_on_source(cx: &mut TestAppContext) {
    let (_fixture, _view, cx) =
        open_repo_with_selected_file_content(cx, "broken.svg", "not an image\n");
    settle_visual(cx);
    assert!(cx.debug_bounds("svg-preview-pane").is_none());
    assert!(cx.debug_bounds("diff-gutter").is_some());
}

#[gpui::test]
fn notebook_opens_a_processed_diff_with_source_and_preview_buttons(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_format_repo_with_selected_file(cx, FormatFixture::NOTEBOOK);
    let shown_path = |view: &gpui::Entity<RepoWindow>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| {
            view.view_model()
                .read(cx)
                .shown
                .diff()
                .map(|diff| diff.path.clone())
        })
    };
    assert_eq!(shown_path(&view, cx).as_deref(), Some("analysis.ipynb.md"));
    assert!(cx.debug_bounds("projection-banner").is_some());
    assert!(cx.debug_bounds("markdown-preview-pane").is_none());

    let source = cx
        .debug_bounds("toggle-projection-source")
        .expect("source toggle");
    cx.simulate_click(source.center(), Modifiers::default());
    settle_visual(cx);
    assert_eq!(
        shown_path(&view, cx).as_deref(),
        Some(FormatFixture::NOTEBOOK)
    );
    assert!(cx.debug_bounds("projection-banner").is_none());

    cx.dispatch_action(ToggleIgnoreWhitespace);
    settle_visual(cx);
    assert_eq!(
        shown_path(&view, cx).as_deref(),
        Some(FormatFixture::NOTEBOOK),
        "a refresh keeps the chosen source view"
    );

    let preview = cx
        .debug_bounds("toggle-projection-preview")
        .expect("preview toggle");
    cx.simulate_click(preview.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("markdown-preview-pane").is_some());

    let preview = cx
        .debug_bounds("toggle-projection-preview")
        .expect("preview toggle");
    cx.simulate_click(preview.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("markdown-preview-pane").is_none());
    assert_eq!(shown_path(&view, cx).as_deref(), Some("analysis.ipynb.md"));
}

#[gpui::test]
fn sarif_opens_rendered_and_its_button_returns_to_source(cx: &mut TestAppContext) {
    let (_fixture, view, cx) = open_format_repo_with_selected_file(cx, FormatFixture::SARIF);
    assert!(cx.debug_bounds("markdown-preview-pane").is_some());
    assert!(cx.debug_bounds("toggle-projection-source").is_none());

    let preview = cx
        .debug_bounds("toggle-projection-preview")
        .expect("preview toggle");
    cx.simulate_click(preview.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("markdown-preview-pane").is_none());
    view.read_with(cx, |view, cx| {
        assert_eq!(
            view.view_model()
                .read(cx)
                .shown
                .projection
                .as_ref()
                .map(|p| p.mode),
            Some(DiffProjectionMode::Raw)
        );
    });
}

#[gpui::test]
fn unparseable_projection_falls_back_to_source_with_a_banner(cx: &mut TestAppContext) {
    let (_fixture, _view, cx) =
        open_repo_with_selected_file_content(cx, "broken.sarif", "{not json\n");
    settle_visual(cx);
    assert!(cx.debug_bounds("markdown-preview-pane").is_none());
    assert!(cx.debug_bounds("diff-gutter").is_some());
    assert!(cx.debug_bounds("projection-banner").is_some());
}

#[gpui::test]
fn another_change_opens_the_same_notebook_in_its_default_view(cx: &mut TestAppContext) {
    let fixture = FormatFixture::build();
    let notebook = fixture.path.join(FormatFixture::NOTEBOOK);
    for (from, to) in [("Sales", "Revenue"), ("Revenue", "Margin")] {
        run_jj_in(&fixture.path, &["new", "-m", to]);
        let edited = fs::read_to_string(&notebook).unwrap().replace(from, to);
        fs::write(&notebook, edited).unwrap();
        run_jj_in(&fixture.path, &["st"]);
    }
    let (view, cx) = open_repo(fixture.path.clone(), cx);

    let source = cx
        .debug_bounds("toggle-projection-source")
        .expect("source toggle");
    cx.simulate_click(source.center(), Modifiers::default());
    settle_visual(cx);

    view.update_in(cx, |view, _, cx| {
        let ix = view
            .view_model()
            .read(cx)
            .graph
            .changes
            .iter()
            .position(|change| change.description.trim() == "Revenue")
            .expect("Revenue change");
        view.select_change(ix, cx);
    });
    settle_visual(cx);

    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(
            vm.shown.diff().map(|diff| diff.path.as_str()),
            Some("analysis.ipynb.md")
        );
    });
}

#[gpui::test]
fn oversized_svg_previews_stay_inside_the_media_pane(cx: &mut TestAppContext) {
    for (width, height) in [(2000, 100), (100, 2000)] {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><rect width="100%" height="100%" fill="red"/></svg>"#
        );
        let (_fixture, _view, cx) = open_repo_with_selected_file_content(cx, "large.svg", &svg);
        cx.simulate_resize(size(px(1200.), px(800.)));
        settle_visual(cx);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        settle_visual(cx);
        let pane = cx.debug_bounds("svg-preview-pane").expect("SVG pane");
        let image = cx.debug_bounds("svg-preview-image").expect("SVG image");
        assert!(
            image.size.width > px(0.) && image.size.height > px(0.),
            "{image:?} in {pane:?}"
        );
        assert!(
            pane.contains(&image.origin) && pane.contains(&image.bottom_right()),
            "{image:?} must fit {pane:?}"
        );
        let header = cx.debug_bounds("diff-copy-path").unwrap();
        assert!(image.origin.y >= header.bottom());
    }
}

#[gpui::test]
fn raster_previews_fit_without_covering_the_header(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let mut previews = Vec::new();
    for (extension, format) in [
        ("png", image::ImageFormat::Png),
        ("jpg", image::ImageFormat::Jpeg),
        ("gif", image::ImageFormat::Gif),
        ("webp", image::ImageFormat::WebP),
        ("bmp", image::ImageFormat::Bmp),
        ("tiff", image::ImageFormat::Tiff),
        ("ico", image::ImageFormat::Ico),
    ] {
        for (width, height) in [(2000, 100), (100, 2000), (24, 24)] {
            let (width, height) = if format == image::ImageFormat::Ico {
                (width.min(256), height.min(256))
            } else {
                (width, height)
            };
            let bitmap = image::RgbImage::from_pixel(width, height, image::Rgb([200, 40, 20]));
            let bitmap = image::DynamicImage::ImageRgb8(bitmap);
            let bitmap = if format == image::ImageFormat::Ico {
                image::DynamicImage::ImageRgba8(bitmap.into_rgba8())
            } else {
                bitmap
            };
            let mut bytes = std::io::Cursor::new(Vec::new());
            bitmap.write_to(&mut bytes, format).unwrap();
            let name = format!("preview-{width}x{height}.{extension}");
            fs::write(fixture.path.join(&name), bytes.into_inner()).expect("write preview");
            previews.push((name, width, height));
        }
    }
    run_jj_in(&fixture.path, &["st"]);

    install_test_globals(cx);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    load_selected_change_files(&view, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle_visual(cx);

    for (name, width, height) in previews {
        select_file(&view, &name, cx);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        settle_visual(cx);
        let pane = cx.debug_bounds("image-preview-pane").expect("image pane");
        let image = cx.debug_bounds("image-preview-image").expect("image");
        assert!(
            image.size.width > px(0.) && image.size.height > px(0.),
            "{name}: {image:?}"
        );
        assert!(
            pane.contains(&image.origin) && pane.contains(&image.bottom_right()),
            "{name}: {image:?} must fit {pane:?}"
        );
        assert!(image.size.width <= px(width as f32), "{name}");
        assert!(image.size.height <= px(height as f32), "{name}");
        assert!(
            image.origin.y >= cx.debug_bounds("diff-copy-path").unwrap().bottom(),
            "{name}"
        );
    }
}

#[gpui::test]
fn copied_or_renamed_image_compares_only_when_its_bytes_changed(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    // BMP is uncompressed, so recoloring a few rows leaves the file similar enough to count as a copy.
    let write = |name: &str, color: [u8; 3], recolored_rows: u32| {
        image::RgbImage::from_fn(40, 30, |_, y| {
            image::Rgb(if y < recolored_rows {
                [20, 40, 200]
            } else {
                color
            })
        })
        .save(fixture.path.join(name))
        .expect("write image");
    };
    write("logo.bmp", [200, 40, 20], 0);
    write("mark.bmp", [20, 200, 40], 0);
    run_jj_in(&fixture.path, &["new"]);
    write("logo.bmp", [200, 40, 20], 5);
    write("logo-copy.bmp", [200, 40, 20], 5);
    fs::rename(
        fixture.path.join("mark.bmp"),
        fixture.path.join("mark-moved.bmp"),
    )
    .expect("rename");
    run_jj_in(&fixture.path, &["st"]);

    install_test_globals(cx);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    load_selected_change_files(&view, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle_visual(cx);
    for (file, expected, compares) in [
        ("logo-copy.bmp", HunkType::Copied, true),
        ("mark-moved.bmp", HunkType::Renamed, false),
    ] {
        select_file(&view, file, cx);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        settle_visual(cx);
        let hunk_type = view.read_with(cx, |view, cx| {
            view.view_model()
                .read(cx)
                .selected_hunk()
                .unwrap()
                .hunk_type
        });
        assert_eq!(hunk_type, expected, "{file}");
        assert_eq!(
            cx.debug_bounds("image-mode-swipe").is_some(),
            compares,
            "{file}"
        );
    }
}

#[gpui::test]
fn modified_image_modes_sit_in_the_file_header(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let write = |color: [u8; 3]| {
        image::RgbImage::from_pixel(40, 30, image::Rgb(color))
            .save(fixture.path.join("logo.png"))
            .expect("write image");
    };
    write([200, 40, 20]);
    run_jj_in(&fixture.path, &["new"]);
    write([20, 40, 200]);
    run_jj_in(&fixture.path, &["st"]);

    install_test_globals(cx);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    load_selected_change_files(&view, cx);
    cx.simulate_resize(size(px(1200.), px(800.)));
    settle_visual(cx);
    select_file(&view, "logo.png", cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    settle_visual(cx);

    let header = cx.debug_bounds("diff-header").expect("file header");
    let swipe = cx.debug_bounds("image-mode-swipe").expect("swipe button");
    assert!(header.contains(&swipe.center()), "{swipe:?} in {header:?}");
    cx.simulate_click(swipe.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("image-overlay-old").is_some());

    let layers = view.read_with(cx, |view, cx| {
        let hunk = view.view_model().read(cx).selected_hunk().unwrap().clone();
        [hunk.old.preview, hunk.new.preview].map(|preview| match preview {
            Some(DiffPreview::Image { path }) => PathBuf::from(path),
            None => panic!("image preview"),
        })
    });
    cx.update(|_, cx| {
        for layer in layers {
            assert!(
                !ImageSource::from(layer).is_asset_cached(cx),
                "app-wide cache"
            );
        }
    });
}

#[gpui::test]
fn markdown_preview_button_toggles_rendered_markdown(cx: &mut TestAppContext) {
    let target = "docs/README.md";
    let markdown = "# Title\n\n- [x] Done\n- [ ] Todo\n\n```mermaid\nflowchart LR\n A --> B\n style A rx:10,ry:10\n```\n";
    let (_fixture, view, cx) = open_repo_with_selected_file_content(cx, target, markdown);

    let toggle = cx
        .debug_bounds("toggle-markdown-preview")
        .expect("markdown preview toggle");
    let edit_file = cx
        .debug_bounds("edit-working-copy-file")
        .expect("edit file button");
    let gap = edit_file.origin.x - toggle.right();
    assert!(
        gap >= px(0.) && gap <= px(8.),
        "markdown preview button should sit with the header actions, just before Edit File; gap was {gap:?}"
    );

    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(
            vm.shown
                .markdown_preview
                .as_ref()
                .map(|document| document.source_bytes()),
            Some(markdown.len())
        );
    });
    assert!(cx.debug_bounds("markdown-preview-pane").is_none());
    let text_gutter_width = cx
        .debug_bounds("diff-gutter")
        .expect("text diff gutter")
        .size
        .width;

    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("markdown-preview-pane").is_some());
    assert!(cx.debug_bounds("markdown-mermaid").is_some());
    cx.update(|window, cx| window.simulate_next_frame(cx));
    settle_visual(cx);
    assert!(cx.debug_bounds("svg-preview-image").is_some());
    let rich_gutter_width = cx
        .debug_bounds("rich-preview-gutter")
        .expect("rich preview gutter")
        .size
        .width;
    assert_eq!(
        rich_gutter_width, text_gutter_width,
        "rich preview should reserve the same gutter width as the text diff"
    );

    let toggle = cx
        .debug_bounds("toggle-markdown-preview")
        .expect("markdown preview toggle after activation");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);
    assert!(cx.debug_bounds("markdown-preview-pane").is_none());
}

#[gpui::test]
fn diff_header_shows_line_counts_in_the_whitespace_mode(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    fs::write(fixture.path.join("ws.txt"), "a b\nkeep\n").expect("write base");
    run_jj_in(&fixture.path, &["describe", "-m", "base"]);
    run_jj_in(&fixture.path, &["new"]);
    fs::write(fixture.path.join("ws.txt"), "a  b\nkeep\nadded\n").expect("write change");
    run_jj_in(&fixture.path, &["st"]);

    install_test_globals(cx);
    cx.update(menus::install);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    settle_visual(cx);
    select_file(&view, "ws.txt", cx);
    let counts = |view: &gpui::Entity<RepoWindow>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| {
            let vm = view.view_model().read(cx);
            vm.stats
                .per_file
                .get("ws.txt")
                .map(|stats| (stats.insertions, stats.deletions))
        })
    };

    assert_eq!(counts(&view, cx), Some((2, 1)));
    assert!(cx.debug_bounds("diff-line-stats").is_some());

    cx.cx
        .update(|cx| cx.dispatch_action(&ToggleIgnoreWhitespace));
    assert_eq!(counts(&view, cx), None);
    settle_visual(cx);
    assert_eq!(counts(&view, cx), Some((1, 0)));
}

#[gpui::test]
fn edited_copies_load_their_diff_and_identical_renames_do_not(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let source: String = (1..=30).map(|n| format!("line {n}\n")).collect();
    fs::write(fixture.path.join("source.txt"), &source).expect("write source");
    fs::write(fixture.path.join("notes.txt"), &source).expect("write notes");
    run_jj_in(&fixture.path, &["new", "-m", "copy and move"]);
    fs::write(
        fixture.path.join("source.txt"),
        format!("{source}source tail\n"),
    )
    .expect("edit source");
    fs::write(
        fixture.path.join("copy.txt"),
        format!("{source}copied tail\n"),
    )
    .expect("write copy");
    fs::rename(
        fixture.path.join("notes.txt"),
        fixture.path.join("moved.txt"),
    )
    .expect("move notes");
    run_jj_in(&fixture.path, &["st"]);
    let (view, cx) = open_repo(fixture.path.clone(), cx);

    select_file(&view, "copy.txt", cx);
    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(vm.shown.old_content.as_deref(), Some(source.as_str()));
        assert!(
            vm.shown
                .new_content
                .as_deref()
                .is_some_and(|new| new.ends_with("copied tail\n"))
        );
    });

    select_file(&view, "moved.txt", cx);
    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(vm.shown.old_content.as_deref(), Some(""));
        assert_eq!(vm.shown.new_content.as_deref(), Some(""));
    });
}

#[gpui::test]
fn compare_view_diffs_copies_against_their_source(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    let source: String = (1..=30).map(|n| format!("line {n}\n")).collect();
    fs::write(fixture.path.join("source.txt"), &source).expect("write source");
    run_jj_in(&fixture.path, &["new", "-m", "unrelated"]);
    fs::write(fixture.path.join("other.txt"), "other\n").expect("write other");
    run_jj_in(&fixture.path, &["new", "-m", "copy source"]);
    fs::write(
        fixture.path.join("source.txt"),
        format!("{source}source tail\n"),
    )
    .expect("edit source");
    fs::write(
        fixture.path.join("copy.txt"),
        format!("{source}copied tail\n"),
    )
    .expect("write copy");
    run_jj_in(&fixture.path, &["st"]);
    let (view, cx) = open_repo(fixture.path.clone(), cx);

    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    view.update_in(cx, |view, _, cx| view.handle_change_row_click(1, shift, cx));
    settle_visual(cx);
    select_file(&view, "copy.txt", cx);

    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert!(
            vm.compare.is_some(),
            "two changes selected compare their range"
        );
        assert_eq!(vm.shown.old_content.as_deref(), Some(source.as_str()));
    });
}

fn select_change_by_description(
    view: &gpui::Entity<RepoWindow>,
    cx: &mut VisualTestContext,
    description: &str,
) {
    view.update_in(cx, |view, _, cx| {
        let ix = {
            let vm = view.view_model().read(cx);
            vm.graph
                .changes
                .iter()
                .position(|change| change.description.trim() == description)
                .unwrap_or_else(|| panic!("fixture should contain a \"{description}\" change"))
        };
        view.view_model()
            .update(cx, |vm, cx| vm.select_change(ix, cx));
    });
    settle_visual(cx);
}

fn open_repo_with_selected_file<'a>(
    cx: &'a mut TestAppContext,
    target: &str,
) -> (
    LinearFixture,
    gpui::Entity<RepoWindow>,
    &'a mut VisualTestContext,
) {
    open_repo_with_selected_file_content(cx, target, "tools\n")
}

fn open_repo_with_selected_file_content<'a>(
    cx: &'a mut TestAppContext,
    target: &str,
    content: impl AsRef<[u8]>,
) -> (
    LinearFixture,
    gpui::Entity<RepoWindow>,
    &'a mut VisualTestContext,
) {
    let fixture = LinearFixture::build();
    let parent = fixture
        .path
        .join(target)
        .parent()
        .expect("target has parent")
        .to_owned();
    fs::create_dir_all(parent).expect("create nested dirs");
    fs::write(fixture.path.join(target), content).expect("write target file");
    run_jj_in(&fixture.path, &["st"]);

    install_test_globals(cx);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    load_selected_change_files(&view, cx);
    settle_visual(cx);

    view.update_in(cx, |view, _, cx| {
        let ix = {
            let vm = view.view_model().read(cx);
            vm.files
                .as_ref()
                .expect("working copy files")
                .iter()
                .position(|hunk| hunk.path == target)
                .expect("target hunk")
        };
        view.select_file(ix, cx);
    });
    settle_visual(cx);

    (fixture, view, cx)
}

fn open_format_repo_with_selected_file<'a>(
    cx: &'a mut TestAppContext,
    target: &str,
) -> (
    FormatFixture,
    gpui::Entity<RepoWindow>,
    &'a mut VisualTestContext,
) {
    let fixture = FormatFixture::build();

    install_test_globals(cx);
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    load_selected_change_files(&view, cx);
    settle_visual(cx);

    view.update_in(cx, |view, _, cx| {
        let ix = {
            let vm = view.view_model().read(cx);
            vm.files
                .as_ref()
                .expect("working copy files")
                .iter()
                .position(|hunk| hunk.path == target)
                .expect("target hunk")
        };
        view.select_file(ix, cx);
    });
    settle_visual(cx);

    (fixture, view, cx)
}

#[gpui::test]
fn background_reload_keeps_a_projected_diff_on_screen(cx: &mut TestAppContext) {
    let (fixture, view, cx) = open_format_repo_with_selected_file(cx, FormatFixture::NOTEBOOK);
    let vm = view.read_with(cx, |view, _| view.view_model().clone());
    let blanked = ever(&vm, cx, |vm| vm.shown.diff().is_none());

    let notebook = fixture.path.join(FormatFixture::NOTEBOOK);
    let source = fs::read_to_string(&notebook).expect("read notebook");
    fs::write(&notebook, format!("{source}\n")).expect("edit notebook");
    vm.update(cx, |vm, cx| vm.handle_working_copy_change(cx));
    settle_visual(cx);

    assert!(!blanked.get());
}

#[gpui::test]
fn annotate_shows_why_blame_failed_to_load(cx: &mut TestAppContext) {
    let fixture = LinearFixture::build();
    fixture.add_tracked_working_copy_edits();
    let (view, cx) = crate::harness::open_fixture(&fixture, cx);
    select_file(&view, "README.md", cx);
    let blob = jj_test::git_stdout(
        &fixture.path,
        &[
            "rev-parse",
            &format!(
                "{}:README.md",
                crate::harness::selected_commit_id(&view, cx)
            ),
        ],
    );
    fs::remove_file(
        fixture
            .path
            .join(".git/objects")
            .join(&blob[..2])
            .join(&blob[2..]),
    )
    .expect("drop the blob");

    view.update_in(cx, |view, _, cx| {
        view.dispatch_context_action(
            jayjay_gpui::repo::window::context_menu::ContextAction::ToggleAnnotateFor(
                "README.md".into(),
            ),
            cx,
        )
    });
    settle_visual(cx);

    assert!(
        cx.debug_bounds("annotate-error").is_some(),
        "a failed blame must show its error, not the generic unavailable note"
    );
}

#[gpui::test]
fn side_by_side_config_drives_initial_render_header_toggle_and_one_sided_diff(
    cx: &mut TestAppContext,
) {
    let fixture = LinearFixture::build();
    fs::write(fixture.path.join("README.md"), "changed\n").expect("write README.md");
    fs::write(fixture.path.join("added.txt"), "brand new\n").expect("write added.txt");
    install_test_globals(cx);
    cx.update(|cx| config::update(cx, |c| c.diff.side_by_side = true));
    let (view, cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
    let cx: &mut VisualTestContext = cx;
    load_selected_change_files(&view, cx);
    settle_visual(cx);

    select_file(&view, "README.md", cx);
    assert!(
        cx.debug_bounds("sbs-new-gutter-row-0").is_some(),
        "newly opened window with side_by_side = true should render two-sided diff side by side"
    );

    select_file(&view, "added.txt", cx);
    assert!(
        cx.debug_bounds("sbs-new-gutter-row-0").is_none(),
        "added-only diff should render unified even when side_by_side = true"
    );
    assert!(
        cx.read(|cx| config::current(cx).diff.side_by_side),
        "rendering a one-sided diff must not turn off side_by_side"
    );

    select_file(&view, "README.md", cx);
    let (selected_change, selected_file, diff_before, stats_before) =
        view.read_with(cx, |view, cx| {
            let vm = view.view_model().read(cx);
            (
                vm.selected,
                vm.selected_file_ix,
                vm.shown.diff().expect("loaded diff").clone(),
                vm.stats.per_file.clone(),
            )
        });

    let toggle = cx.debug_bounds("toggle-mode").expect("mode toggle button");
    cx.simulate_click(toggle.center(), Modifiers::default());
    settle_visual(cx);

    assert!(
        !cx.read(|cx| config::current(cx).diff.side_by_side),
        "header layout toggle must persist side_by_side = false"
    );
    assert!(
        cx.debug_bounds("sbs-new-gutter-row-0").is_none(),
        "header layout toggle must switch the diff to unified"
    );
    view.read_with(cx, |view, cx| {
        let vm = view.view_model().read(cx);
        assert_eq!(vm.selected, selected_change);
        assert_eq!(vm.selected_file_ix, selected_file);
        assert!(Arc::ptr_eq(
            vm.shown.diff().expect("loaded diff"),
            &diff_before
        ));
        assert!(Arc::ptr_eq(&vm.stats.per_file, &stats_before));
    });
}

#[gpui::test]
fn side_by_side_config_updates_all_open_windows_live(cx: &mut TestAppContext) {
    let open_changed = |cx: &mut TestAppContext| {
        let fixture = LinearFixture::build();
        fs::write(fixture.path.join("README.md"), "changed\n").expect("write README.md");
        let (view, view_cx) = cx.add_window_view(|_, cx| RepoWindow::new(fixture.path.clone(), cx));
        let handle = view_cx.window_handle();
        load_selected_change_files(&view, view_cx);
        settle_visual(view_cx);
        select_file(&view, "README.md", view_cx);
        assert!(view_cx.debug_bounds("sbs-new-gutter-row-0").is_none());
        (fixture, handle)
    };

    install_test_globals(cx);
    cx.update(menus::install);
    let (_first_fixture, first_window) = open_changed(cx);
    let (_second_fixture, second_window) = open_changed(cx);

    cx.update(|cx| cx.dispatch_action(&ToggleSideBySideDiff));
    for (window, label) in [(first_window, "first"), (second_window, "second")] {
        let mut window_cx = VisualTestContext::from_window(window, cx);
        settle_visual(&mut window_cx);
        assert!(
            window_cx.debug_bounds("sbs-new-gutter-row-0").is_some(),
            "ToggleSideBySideDiff should switch the {label} open window to side-by-side"
        );
    }

    let mut first_cx = VisualTestContext::from_window(first_window, cx);
    let toggle = first_cx
        .debug_bounds("toggle-mode")
        .expect("mode toggle button");
    first_cx.simulate_click(toggle.center(), Modifiers::default());
    for (window, label) in [(first_window, "first"), (second_window, "second")] {
        let mut window_cx = VisualTestContext::from_window(window, cx);
        settle_visual(&mut window_cx);
        assert!(
            window_cx.debug_bounds("sbs-new-gutter-row-0").is_none(),
            "toggling in one window should switch the {label} open window back to unified"
        );
    }
    assert!(!cx.read(|cx| config::current(cx).diff.side_by_side));
}
