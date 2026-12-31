use super::{colored, emphasized};
use crate::{DiffSpanStyle, FileDiff, compute_file_diff, compute_file_diff_syntax};

#[test]
fn wrapped_statement_keeps_its_tokens_and_review_groups() {
    let old = "fn f() {\n    let café = process(input);\n}\n";
    let new = "fn f() {\n    if ready {\n        let café = process(input);\n    }\n}\n";
    let diff = compute_file_diff("a.rs", old, new, false);
    let groups = crate::change_groups(&diff.lines);
    let rows = |d: &FileDiff| {
        d.lines
            .iter()
            .map(|l| {
                (
                    l.old_line_position,
                    l.new_line_position,
                    l.text(),
                    l.style,
                    l.spans
                        .iter()
                        .flat_map(|s| s.text.bytes().map(|_| s.token))
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>()
    };
    let original = rows(&diff);
    let diff = compute_file_diff_syntax("a.rs", old, new, false);
    assert_eq!(emphasized(&diff, DiffSpanStyle::Removed), "");
    assert_eq!(emphasized(&diff, DiffSpanStyle::Added), "");
    assert_eq!(rows(&diff), original);
    assert_eq!(crate::change_groups(&diff.lines), groups);
}

#[test]
fn reflowed_calls_highlight_changed_arguments_and_punctuation() {
    for (file, old, new) in [
        (
            "a.rs",
            "fn f() {\n    connect(host, 8080, true);\n}\n",
            "fn f() {\n    connect(\n        host,\n        9090,\n        true,\n    );\n}\n",
        ),
        (
            "a.ts",
            "connect(host, 8080, true);\n",
            "connect(\n host, 9090, true,\n);\n",
        ),
        (
            "a.swift",
            "connect(host, 8080, true)\n",
            "connect(\n host, 9090, true\n)\n",
        ),
    ] {
        let diff = compute_file_diff_syntax(file, old, new, false);
        assert_eq!(emphasized(&diff, DiffSpanStyle::Removed), "8080");
        assert_eq!(
            emphasized(&diff, DiffSpanStyle::Added),
            if file == "a.swift" { "9090" } else { "9090," }
        );
    }
}

#[test]
fn unavailable_syntax_and_single_pairs_keep_word_highlights() {
    for (file, old, new) in [
        (
            "a.rs",
            "fn f() {\n    a();\n}\n",
            "fn f() {\n    b();\n    c();\n",
        ),
        ("a.txt", "a b\n", "a c\nd\n"),
        (
            "a.rs",
            "fn f() { log(\"old value\"); }\n",
            "fn f() { log(\"new value\"); }\n",
        ),
    ] {
        let before = compute_file_diff(file, old, new, false);
        let diff = compute_file_diff_syntax(file, old, new, false);
        assert_eq!(format!("{:?}", diff.lines), format!("{:?}", before.lines));
    }
}

#[test]
fn rewrapped_imports_do_not_mark_shifted_names_as_replacements() {
    let old = "use cli::{\n    CONFIG, IMPORT, REVIEW, TOOL,\n    WORKSPACE,\n};\n";
    let new = "use cli::{\n    CONFIG, IMPORT, MCP, REVIEW,\n    TOOL, WORKSPACE,\n};\n";
    let diff = compute_file_diff_syntax("cli.rs", old, new, false);
    assert_eq!(emphasized(&diff, DiffSpanStyle::Removed), "");
    assert_eq!(emphasized(&diff, DiffSpanStyle::Added), "MCP,");
}

#[test]
fn syntax_emphasis_tracks_edits_and_cache_hits() {
    let old = "fn run() {\n    emit(1, 2);\n    wait();\n    finish(3);\n}\n";
    let first = "fn run() {\n    emit(\n        1, 4);\n    wait();\n    finish(\n        5);\n}\n";
    let added = |new: &str| {
        let diff = compute_file_diff_syntax("example.rs", old, new, false);
        emphasized(&diff, DiffSpanStyle::Added)
    };
    assert_eq!(added(first), "45");
    assert_eq!(added(&first.replace("1, 4", "1, 7")), "75");
    assert_eq!(added(first), "45");
}

#[test]
fn adjacent_prose_edits_keep_word_emphasis() {
    for (path, old, new, removed, added) in [
        (
            "a.rs",
            "// the fox\n// the red dog\n",
            "// the red fox\n// the dog\n",
            "red ",
            "red ",
        ),
        (
            "a.rs",
            "// alpha one\n// beta two\n",
            "// alpha uno\n// beta dos\n",
            "onetwo",
            "unodos",
        ),
        (
            "a.swift",
            "/// Returns the old value.\n/// Uses the primary entry.\n",
            "/// Returns the new value.\n/// Uses the backup entry.\n",
            "oldprimary",
            "newbackup",
        ),
        (
            "a.rs",
            "fn f() {\n log(\"the quick brown fox\");\n log(\"the lazy dog\");\n}\n",
            "fn f() {\n log(\"the quick red fox\");\n log(\"the calm dog\");\n}\n",
            "brownlazy",
            "redcalm",
        ),
    ] {
        for diff in [
            compute_file_diff(path, old, new, false),
            compute_file_diff_syntax(path, old, new, false),
        ] {
            assert_eq!(emphasized(&diff, DiffSpanStyle::Removed), removed, "{path}");
            assert_eq!(emphasized(&diff, DiffSpanStyle::Added), added, "{path}");
        }
    }
}

#[test]
fn reflowed_call_colors_only_the_replaced_and_added_arguments() {
    let old = "fn f() {\n    log(target, level, \"old\");\n}\n";
    let new = "fn f() {\n    log(\n        target,\n        level,\n        \"new\",\n        \"extra\",\n    );\n}\n";
    let diff = compute_file_diff_syntax("a.rs", old, new, false);
    assert_eq!(emphasized(&diff, DiffSpanStyle::Removed), "\"old\"");
    assert_eq!(emphasized(&diff, DiffSpanStyle::Added), "");
    assert_eq!(
        colored(&diff),
        [
            "-log(target, level, \"old\");",
            "+\"new\",",
            "+\"extra\",",
            "+);"
        ]
    );
}

#[test]
fn rewritten_string_stays_visible_next_to_changed_identifiers() {
    let old = "fn f() {\n    foo(a, \"starting up\", first_argument, second_argument,\n        third_argument, fourth_argument, fifth_argument);\n}\n";
    let new = "fn f() {\n    bar(b, \"all done\",\n        first_argument, second_argument, third_argument, fourth_argument, fifth_argument);\n}\n";
    let diff = compute_file_diff_syntax("a.rs", old, new, false);
    assert_eq!(
        emphasized(&diff, DiffSpanStyle::Removed),
        "fooa\"starting up\""
    );
    assert_eq!(emphasized(&diff, DiffSpanStyle::Added), "barb\"all done\"");
}

#[test]
fn shared_tokens_stay_with_the_matching_statement() {
    let rust = "fn f() {\n    let x = compute(1);\n}\n";
    for (path, old, new, expected) in [
        (
            "a.rs",
            rust,
            "fn f() {\n    let x = compute(2);\n    log(x);\n}\n",
            "2",
        ),
        (
            "a.swift",
            "func f() {\n    let x = compute(1)\n}\n",
            "func f() {\n    let x = compute(2)\n    log(x)\n}\n",
            "2",
        ),
        (
            "a.rs",
            rust,
            "fn f() {\n    let x = compute(2);\n    log(x);\n    save(x);\n}\n",
            "2",
        ),
        (
            "a.rs",
            "fn f() {\n    let x = a(1);\n}\n",
            "fn f() {\n    let y = b();\n    let x = a(2);\n}\n",
            "2",
        ),
        (
            "a.rs",
            rust,
            "fn f() {\n    let x = compute(\n        2,\n    );\n    log(x);\n}\n",
            "",
        ),
        (
            "a.swift",
            "func f() {\n    let x = a(1)\n}\n",
            "func f() {\n    let y = b()\n    let x = a(2)\n    log(x)\n}\n",
            "2",
        ),
    ] {
        for (before, after, short, long) in [
            (old, new, DiffSpanStyle::Removed, DiffSpanStyle::Added),
            (new, old, DiffSpanStyle::Added, DiffSpanStyle::Removed),
        ] {
            let diff = compute_file_diff_syntax(path, before, after, false);
            assert_eq!(emphasized(&diff, short), "1", "{path}");
            assert_eq!(emphasized(&diff, long), expected, "{path} {after}");
        }
    }
}

#[test]
fn edits_beside_new_lines_look_like_the_word_diff() {
    for (path, old, new) in [
        (
            "a.rs",
            "fn a() {\n    run(path, old, new, true, false)\n}\n",
            "fn a() {\n    run(path, old, new, true, Highlight::Words)\n}\n\n/// Syntax.\nfn b(\n    path: &str,\n) {\n    run(path, old, new, true, Highlight::Syntax)\n}\n",
        ),
        (
            "a.rs",
            "fn f() {\n    foo(a, \"starting the server now\");\n}\n",
            "fn f() {\n    bar(b, \"shutdown complete, bye!\");\n    more();\n}\n",
        ),
        (
            "a.rs",
            "fn f() {\n    for path in paths {\n        windows.remove(path).close();\n    }\n}\n",
            "fn f() {\n    let left = stores(paths);\n    let closed = all(paths).subtract(left);\n    closed.notify(path);\n}\n",
        ),
        (
            "a.rs",
            "fn f() {}\n/* a old\n   b */",
            "fn f() {}\n/* a new\n   b */\n",
        ),
    ] {
        for (old, new) in [(old, new), (new, old)] {
            let words = compute_file_diff(path, old, new, false);
            let syntax = compute_file_diff_syntax(path, old, new, false);
            for side in [DiffSpanStyle::Removed, DiffSpanStyle::Added] {
                assert_eq!(emphasized(&syntax, side), emphasized(&words, side), "{new}");
            }
        }
    }
}
