use gpui::{EntityInputHandler, TestAppContext, VisualContext, VisualTestContext};
use jayjay_core::diff::LinePosition;
use jayjay_gpui::app::theme::Theme;
use jayjay_gpui::ui::text_area::{self, TextArea};

#[gpui::test]
fn text_area_supports_readline_style_line_editing(cx: &mut TestAppContext) {
    install_text_area_test_bindings(cx);
    let (input, cx) = cx.add_window_view(|_, cx| TextArea::new("", "Message", true, 80., cx));
    let cx: &mut VisualTestContext = cx;

    cx.focus(&input);
    cx.simulate_input("alpha\nbeta");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input(">");
    cx.simulate_keystrokes("ctrl-e");
    cx.simulate_input("<");
    cx.simulate_keystrokes("cmd-backspace");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "alpha\n");
    });
}

#[gpui::test]
fn text_area_supports_alt_word_navigation(cx: &mut TestAppContext) {
    install_text_area_test_bindings(cx);
    let (input, cx) = cx.add_window_view(|_, cx| TextArea::new("", "Message", true, 80., cx));
    let cx: &mut VisualTestContext = cx;

    cx.focus(&input);
    cx.simulate_input("alpha beta_gamma, delta");
    cx.simulate_keystrokes("home alt-right");
    cx.simulate_input("|");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "alpha| beta_gamma, delta");
    });

    input.update_in(cx, |input, _, cx| {
        input.set_text("alpha beta_gamma, delta", cx);
    });
    cx.simulate_keystrokes("home alt-right alt-right");
    cx.simulate_input("|");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "alpha beta_gamma|, delta");
    });

    input.update_in(cx, |input, _, cx| {
        input.set_text("alpha beta_gamma, delta", cx);
    });
    cx.simulate_keystrokes("alt-left");
    cx.simulate_input("|");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "alpha beta_gamma, |delta");
    });

    input.update_in(cx, |input, _, cx| {
        input.set_text("alpha beta_gamma, delta", cx);
    });
    cx.simulate_keystrokes("alt-left alt-left");
    cx.simulate_input("|");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "alpha |beta_gamma, delta");
    });
}

#[gpui::test]
fn text_area_supports_alt_delete_previous_word(cx: &mut TestAppContext) {
    install_text_area_test_bindings(cx);
    let (input, cx) = cx.add_window_view(|_, cx| TextArea::new("", "Message", true, 80., cx));
    let cx: &mut VisualTestContext = cx;

    cx.focus(&input);
    cx.simulate_input("alpha beta gamma");
    cx.simulate_keystrokes("alt-backspace");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "alpha beta ");
    });

    cx.simulate_keystrokes("alt-delete");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "alpha ");
    });
}

#[gpui::test]
fn text_area_supports_vertical_navigation(cx: &mut TestAppContext) {
    install_text_area_test_bindings(cx);
    let (input, cx) = cx.add_window_view(|_, cx| TextArea::new("", "Message", true, 80., cx));
    let cx: &mut VisualTestContext = cx;

    cx.focus(&input);
    cx.simulate_input("abcd\nefgh\nij");
    cx.simulate_keystrokes("up");
    cx.simulate_input("|");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "abcd\nef|gh\nij");
    });

    input.update_in(cx, |input, _, cx| {
        input.set_text("abcd\nefgh\nij", cx);
    });
    cx.simulate_keystrokes("up down");
    cx.simulate_input("|");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "abcd\nefgh\nij|");
    });
}

#[gpui::test]
fn text_area_supports_readline_delete_and_shift_enter(cx: &mut TestAppContext) {
    install_text_area_test_bindings(cx);
    let (input, cx) = cx.add_window_view(|_, cx| TextArea::new("", "Message", true, 80., cx));
    let cx: &mut VisualTestContext = cx;

    cx.focus(&input);
    cx.simulate_input("alpha");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("beta");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "alpha\nbeta");
    });

    cx.simulate_keystrokes("ctrl-u");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "alpha\n");
    });

    input.update_in(cx, |input, _, cx| {
        input.set_text("alpha beta\ngamma", cx);
    });
    cx.simulate_keystrokes("ctrl-a ctrl-k");

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "alpha beta\n");
    });
}

#[gpui::test]
fn text_area_ime_marked_selection_after_multibyte_text_does_not_panic(cx: &mut TestAppContext) {
    install_text_area_test_bindings(cx);
    let (input, cx) = cx.add_window_view(|_, cx| TextArea::new("", "Message", true, 80., cx));
    let cx: &mut VisualTestContext = cx;

    cx.focus(&input);
    cx.simulate_input("é"); // pre-existing non-ASCII text (2 UTF-8 bytes) before composition

    // AppKit's marked-text selection is UTF-16 and relative to the marked run; mapping it against
    // the whole content used to land the end offset mid-character (inside the first あ).
    input.update_in(cx, |input, window, cx| {
        input.replace_and_mark_text_in_range(None, "ああ", Some(0..1), window, cx);
    });

    // Copy byte-slices the selection; a non-char-boundary range panics.
    cx.simulate_keystrokes("cmd-c");

    cx.read_from_clipboard()
        .and_then(|item| item.text())
        .map(|text| assert_eq!(text, "あ"))
        .expect("copy should place the first composed glyph on the clipboard");
    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "éああ");
    });
}

fn install_text_area_test_bindings(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(Theme::light());
        cx.bind_keys(text_area::key_bindings("cmd"));
    });
}

#[gpui::test]
fn code_editor_highlights_and_refreshes_syntax_without_changing_text(cx: &mut TestAppContext) {
    install_text_area_test_bindings(cx);
    let original = "fn main() { println!(\"bird 🐦\"); }\n";
    let (input, cx) =
        cx.add_window_view(|_, cx| TextArea::code_editor(original, "main.rs", "Code", 80., cx));
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), original);
        assert!(input.has_syntax_highlights());
        assert!(input.has_current_syntax_highlights());
    });

    input.update_in(cx, |input, _, cx| {
        input.set_text("let value = \"updated\";\n", cx);
        assert!(!input.has_current_syntax_highlights());
    });
    cx.run_until_parked();
    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), "let value = \"updated\";\n");
        assert!(input.has_syntax_highlights());
        assert!(input.has_current_syntax_highlights());
    });
}

#[gpui::test]
fn code_editor_highlights_markdown_structure(cx: &mut TestAppContext) {
    install_text_area_test_bindings(cx);
    let markdown = "# JayJay\nRead **carefully** and open [the guide](https://example.com).\n";
    let (input, cx) = cx
        .add_window_view(|_, cx| TextArea::code_editor(markdown, "README.md", "Markdown", 80., cx));
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();

    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), markdown);
        assert!(input.has_syntax_highlights());
    });
}

#[gpui::test]
fn long_content_scrolls_caret_into_view_and_wheel_scrolls(cx: &mut TestAppContext) {
    use gpui::{ScrollDelta, ScrollEvent, TouchPhase, point, px, size};

    install_text_area_test_bindings(cx);
    let (input, cx) = cx.add_window_view(|_, cx| TextArea::new("", "Message", true, 80., cx));
    let cx: &mut VisualTestContext = cx;
    cx.simulate_resize(size(px(300.), px(120.)));

    cx.focus(&input);
    // 10 lines at 18px in a 68px viewport (80 minus 12 vertical padding).
    cx.simulate_input("l0\nl1\nl2\nl3\nl4\nl5\nl6\nl7\nl8\nl9");
    cx.run_until_parked();
    input.read_with(cx, |input, _| {
        assert_eq!(
            input.scroll_offset_y(),
            px(112.),
            "caret at the end must scroll the tail into view"
        );
    });

    let wheel = |cx: &mut VisualTestContext, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(50.), px(40.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        cx.run_until_parked();
    };

    wheel(cx, 40.);
    input.read_with(cx, |input, _| {
        assert_eq!(input.scroll_offset_y(), px(72.), "wheel up scrolls back");
    });
    wheel(cx, 1000.);
    input.read_with(cx, |input, _| {
        assert_eq!(input.scroll_offset_y(), px(0.), "clamped at the top");
    });
    wheel(cx, -1000.);
    input.read_with(cx, |input, _| {
        assert_eq!(input.scroll_offset_y(), px(112.), "clamped at the bottom");
    });

    cx.simulate_keystrokes("cmd-up");
    cx.run_until_parked();
    input.read_with(cx, |input, _| {
        assert_eq!(
            input.scroll_offset_y(),
            px(0.),
            "moving the caret to the document start must scroll it into view"
        );
    });
}

#[gpui::test]
fn line_numbers_skip_wrapped_continuations(cx: &mut TestAppContext) {
    use gpui::{px, size};

    install_text_area_test_bindings(cx);
    let content = format!("short\n{}\nlast\n", "wide ".repeat(80));
    let (input, cx) =
        cx.add_window_view(|_, cx| TextArea::new(content, "", true, 400., cx).with_line_numbers());
    let cx: &mut VisualTestContext = cx;
    cx.simulate_resize(size(px(360.), px(400.)));
    cx.run_until_parked();

    let rows = input.read_with(cx, |input, _| input.line_number_rows());
    assert_eq!(rows[2], None, "the wrapped continuation carries no number");
    assert_eq!(
        rows.iter().copied().flatten().collect::<Vec<_>>(),
        LinePosition::all().take(4).collect::<Vec<_>>()
    );
}

#[gpui::test]
fn read_only_text_area_rejects_typing_until_unlocked(cx: &mut TestAppContext) {
    install_text_area_test_bindings(cx);
    let (input, cx) = cx.add_window_view(|_, cx| TextArea::new("name", "", false, 32., cx));
    let cx: &mut VisualTestContext = cx;
    cx.focus(&input);

    input.update(cx, |input, cx| input.set_read_only(true, cx));
    cx.simulate_input("-x");
    cx.simulate_keystrokes("backspace");
    input.read_with(cx, |input, _| assert_eq!(input.text(), "name"));

    input.update(cx, |input, cx| input.set_read_only(false, cx));
    cx.simulate_input("-x");
    input.read_with(cx, |input, _| assert_eq!(input.text(), "name-x"));
}

#[gpui::test]
fn text_area_reports_caret_bounds_while_composing(cx: &mut TestAppContext) {
    use gpui::{Bounds, point, px, size};

    install_text_area_test_bindings(cx);
    let (input, cx) = cx.add_window_view(|_, cx| TextArea::new("", "Message", true, 80., cx));
    let cx: &mut VisualTestContext = cx;

    cx.focus(&input);
    cx.simulate_input("a");
    cx.run_until_parked();

    let field = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(68.)));
    input.update_in(cx, |input, window, cx| {
        input.replace_and_mark_text_in_range(None, "ni", Some(0..2), window, cx);
        let caret = input
            .bounds_for_range(1..3, field, window, cx)
            .expect("the IME asks for the marked text's rect before the next paint");
        assert!(
            caret.left() > field.left(),
            "the rect starts after the typed glyph"
        );
        assert_eq!(caret.top(), field.top());
    });
}

#[gpui::test]
fn code_spacing_change_keeps_text_and_top_line_and_clicks_land_on_spaced_lines(
    cx: &mut TestAppContext,
) {
    use gpui::{Modifiers, MouseButton, ScrollDelta, ScrollEvent, TouchPhase, point, px, size};
    use jayjay_gpui::app::config::AppConfig;

    install_text_area_test_bindings(cx);
    let content = (0..60).map(|n| format!("l{n:02}\n")).collect::<String>();
    let (input, cx) = cx.add_window_view(|_, cx| {
        TextArea::code_editor(content.clone(), "notes.txt", "Code", 200., cx)
    });
    let cx: &mut VisualTestContext = cx;
    cx.simulate_resize(size(px(300.), px(220.)));
    cx.run_until_parked();
    cx.simulate_event(ScrollEvent {
        position: point(px(50.), px(40.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-180.))),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    cx.run_until_parked();
    input.read_with(cx, |input, _| assert_eq!(input.scroll_offset_y(), px(180.)));

    cx.update(|_, cx| {
        let mut config = AppConfig::default();
        config.code_line_spacing = 2.;
        cx.set_global(Theme::light().with_typography(&config));
    });
    input.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    input.read_with(cx, |input, _| {
        assert_eq!(input.text(), content);
        assert_eq!(
            input.scroll_offset_y(),
            px(360.),
            "line 10 stays at the top"
        );
    });

    // Line 11 occupies 36 px; its lower half is the added spacing below the glyphs.
    let y = px(7. + 36. + 30.);
    cx.simulate_mouse_down(point(px(8.), y), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point(px(8.), y), MouseButton::Left, Modifiers::none());
    let caret = input.update_in(cx, |input, window, cx| {
        input
            .selected_text_range(false, window, cx)
            .map(|selection| selection.range.start)
    });
    assert_eq!(caret, Some(11 * 4));
}
