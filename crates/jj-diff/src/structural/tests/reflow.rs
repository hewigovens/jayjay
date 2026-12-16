use super::{SMALL, colored, detected, emphasized, long_big, moved_rows};
use crate::{DiffSpanStyle, compute_file_diff, compute_file_diff_syntax};

#[test]
fn only_rows_with_changed_code_keep_their_color() {
    for (path, old, new, expected) in [
        (
            "wrapper.swift",
            "var keys: some View {\n    Group {\n        if recording {\n            Text(prompt).font(.body)\n        } else {\n            Caps(binding.chords)\n        }\n    }\n}\n",
            "var keys: some View {\n    if recording {\n        Text(prompt).font(.body)\n    } else {\n        Caps(binding.chords)\n    }\n}\n",
            &["-Group {", "-}"][..],
        ),
        (
            "imports.rs",
            "use gpui::{\n    AnyElement, Bounds, Div, Entity, IntoElement,\n    MouseButton, Pixels, Point, Window,\n};\n",
            "use gpui::{\n    AnyElement, Bounds, Div, Entity,\n    Img, IntoElement, MouseButton,\n    Pixels, Point, Window,\n};\n",
            &["+Img, IntoElement, MouseButton,"],
        ),
        (
            "duplicate.rs",
            "fn f() {\n    refresh(&state);\n    refresh(&state);\n    if ready {\n        launch(&state, window);\n    }\n}\n",
            "fn f() {\n    refresh(&state);\n    launch(&state, window);\n}\n",
            &["-refresh(&state);", "-if ready {", "-}"],
        ),
        (
            "argument.rs",
            "fn f() {\n    connect(host, port);\n    disconnect(host, port);\n}\n",
            "fn f() {\n    connect(host, port, timeout);\n    disconnect(host, port, timeout);\n}\n",
            &[
                "-connect(host, port);",
                "+connect(host, port, timeout);",
                "-disconnect(host, port);",
                "+disconnect(host, port, timeout);",
            ],
        ),
        (
            "reorder.ts",
            "interface Other {\n    id: string;\n    path: string;\n}\ninterface Note {\n    id: string;\n    path: string;\n    side: \"old\" | \"new\";\n    line: number;\n    body: string;\n}\n",
            "interface Other {\n    id: string;\n    path: string;\n}\ninterface Note {\n    side: \"old\" | \"new\";\n    line: number;\n    id: string;\n    path: string;\n    body: string;\n}\n",
            &[
                "+side: \"old\" | \"new\";",
                "+line: number;",
                "-side: \"old\" | \"new\";",
                "-line: number;",
            ],
        ),
        (
            "moved_copy.rs",
            "fn top() {\n    if ready {\n        refresh(&state, window);\n    }\n}\nfn kept() {\n    let v0 = compute(0);\n    let v1 = compute(1);\n    let v2 = compute(2);\n    let v3 = compute(3);\n    let v4 = compute(4);\n    let v5 = compute(5);\n    let v6 = compute(6);\n    let v7 = compute(7);\n    let v8 = compute(8);\n    let v9 = compute(9);\n    let v10 = compute(10);\n    let v11 = compute(11);\n}\nfn moved() {\n    refresh(&state, window);\n    launch(&state, window);\n    finish(&state, window);\n}\n",
            "fn moved() {\n    refresh(&state, window);\n    launch(&state, window);\n    finish(&state, window);\n}\nfn kept() {\n    let v0 = compute(0);\n    let v1 = compute(1);\n    let v2 = compute(2);\n    let v3 = compute(3);\n    let v4 = compute(4);\n    let v5 = compute(5);\n    let v6 = compute(6);\n    let v7 = compute(7);\n    let v8 = compute(8);\n    let v9 = compute(9);\n    let v10 = compute(10);\n    let v11 = compute(11);\n}\n",
            &[
                "-fn top() {",
                "-if ready {",
                "-refresh(&state, window);",
                "-}",
                "-}",
            ],
        ),
        (
            "leaves_block.rs",
            "fn execute() {\n    if ready {\n        prepare();\n        perform_action();\n        finish_action();\n    }\n}\n",
            "fn execute() {\n    if ready {\n        prepare();\n    }\n    perform_action();\n    finish_action();\n}\n",
            &[
                "-perform_action();",
                "-finish_action();",
                "+perform_action();",
                "+finish_action();",
            ],
        ),
        (
            "indent.py",
            "if ready:\n    launch(state)\n    refresh(state)\n",
            "if ready:\n    launch(state)\nrefresh(state)\nclose(state)\n",
            &["-refresh(state)", "+refresh(state)", "+close(state)"],
        ),
    ] {
        let diff = compute_file_diff_syntax(path, old, new, false);
        assert_eq!(colored(&diff), expected, "{path}");
        let diff = compute_file_diff(path, old, new, false);
        assert!(diff.lines.iter().all(|line| !line.reflowed), "{path}");
    }
}

#[test]
fn line_breaks_and_spaces_that_change_the_code_keep_their_color() {
    for (path, old, new, expected) in [
        (
            "split_return.js",
            "function result() {\n    return computeValue();\n}\n",
            "function result() {\n    return\n        computeValue();\n}\n",
            &["-return computeValue();", "+return", "+computeValue();"][..],
        ),
        (
            "increment.js",
            "counter = value\n++offset;\n",
            "counter = value++\noffset;\n",
            &[
                "-counter = value",
                "+counter = value++",
                "-++offset;",
                "+offset;",
            ],
        ),
        (
            "call.go",
            "package a\n\nfunc f() {\n\tresult = factory\n\t(callback)()\n}\n",
            "package a\n\nfunc f() {\n\tresult = factory(callback)()\n}\n",
            &[
                "-result = factory",
                "+result = factory(callback)()",
                "-(callback)()",
            ],
        ),
        (
            "spaces.html",
            "<p>Hello <b>world</b></p>\n",
            "<p>Hello<b>world</b>\n</p>\n",
            &[
                "-<p>Hello <b>world</b></p>",
                "+<p>Hello<b>world</b>",
                "+</p>",
            ],
        ),
        (
            "spaces.tsx",
            "const a = (\n    <p>Hello {name} <b>{world}</b></p>\n);\n",
            "const a = (\n    <p>\n        Hello {name}\n        <b>{world}</b>\n    </p>\n);\n",
            &[
                "-<p>Hello {name} <b>{world}</b></p>",
                "+Hello {name}",
                "+<b>{world}</b>",
            ],
        ),
        (
            "wrapped.tsx",
            "const a = (\n    <p>{greeting}<b>{world}</b></p>\n);\n",
            "const a = (\n    <p>\n        {greeting}\n        <b>{world}</b>\n    </p>\n);\n",
            &[],
        ),
    ] {
        let diff = compute_file_diff_syntax(path, old, new, false);
        assert_eq!(colored(&diff), expected, "{path}");
    }
}

#[test]
fn rewritten_rows_beside_dimmed_code_have_no_emphasis() {
    for args in ["", "x"] {
        let old = format!(
            "fn execute() {{\n    initialize_database({args});\n    refresh_display();\n}}\n"
        );
        let new = format!(
            "fn execute() {{\n    terminate_workers({args});\n        refresh_display();\n}}\n"
        );
        let diff = compute_file_diff_syntax("a.rs", &old, &new, false);
        assert_eq!(colored(&diff).len(), 2, "{args}");
        assert_eq!(emphasized(&diff, DiffSpanStyle::Removed), "", "{args}");
        assert_eq!(emphasized(&diff, DiffSpanStyle::Added), "", "{args}");
    }
}

#[test]
fn kept_lines_inside_one_comment_do_not_stall_the_analysis() {
    let old = "/*\nold */\n  /*\nkept */\n";
    let new = "/*\nkept */\nf();\n";
    let (send, done) = std::sync::mpsc::channel();
    std::thread::spawn(move || send.send(compute_file_diff_syntax("a.js", old, new, true)));
    assert!(done.recv_timeout(std::time::Duration::from_secs(5)).is_ok());
}

#[test]
fn dimmed_code_links_to_a_copy_that_is_out_of_sight() {
    for (count, expected) in [(12, &[('-', 2, 3), ('+', 3, 2)][..]), (4, &[])] {
        let body = |indent: &str| -> String {
            (0..count)
                .map(|i| format!("{indent}let v{i} = compute({i});\n"))
                .collect()
        };
        let old = format!("fn f() {{\n{}}}\n", body("    "));
        let new = format!(
            "fn f() {{\n    if ready {{\n{}    }}\n}}\n",
            body("        ")
        );
        let diff = compute_file_diff_syntax("wrapped.rs", &old, &new, false);
        let labels: Vec<_> = moved_rows(&diff)
            .into_iter()
            .filter(|row| row.3)
            .map(|(sign, own, copy, _)| (sign, own, copy))
            .collect();
        assert_eq!(labels, expected);
        assert_eq!(colored(&diff), ["+if ready {", "+}"]);
    }
}

#[test]
fn moved_code_is_dimmed_where_it_links_to_its_copy() {
    let big = long_big();
    let (old, new) = (format!("{SMALL}{big}"), format!("{big}{SMALL}"));
    let mut diff = compute_file_diff_syntax("moved.rs", &old, &new, false);
    let rows = moved_rows(&diff);
    assert_eq!(rows, moved_rows(&detected("moved.rs", &old, &new, false)));
    assert!(!rows.is_empty() && colored(&diff).is_empty());
    diff.detect_moves(&old, &new);
    assert_eq!(moved_rows(&diff), rows);
}
