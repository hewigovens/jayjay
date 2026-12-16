use std::time::{Duration, Instant};

use super::moved_lines::MovedLines;
use crate::{DiffSpanStyle, FileDiff, MovedRow, compute_file_diff, compute_file_diff_syntax};

const SMALL: &str = "fn small() {\n    x(1);\n}\n";
const BIG: &str = "fn big() {\n    let a = compute(1, 2);\n    let b = compute(3, 4);\n    let c = compute(5, 6);\n}\n";

fn long_big() -> String {
    let body: String = (0..12)
        .map(|i| format!("    let v{i} = compute({i});\n"))
        .collect();
    format!("fn big() {{\n{body}}}\n")
}

fn detected(path: &str, old: &str, new: &str, ignore_whitespace: bool) -> FileDiff {
    let mut diff = compute_file_diff(path, old, new, ignore_whitespace);
    diff.detect_moves(old, new);
    diff
}

/// Changed rows that carry a move, as (sign, own line, counterpart line, starts block).
fn moved_rows(diff: &FileDiff) -> Vec<(char, u32, u32, bool)> {
    diff.lines
        .iter()
        .filter_map(|line| {
            let MovedRow {
                counterpart_line,
                starts_block,
            } = line.moved?;
            let (sign, own) = if line.style == DiffSpanStyle::Removed {
                ('-', line.old_line_no?)
            } else {
                ('+', line.new_line_no?)
            };
            Some((sign, own, counterpart_line, starts_block))
        })
        .collect()
}

#[test]
fn moved_function_rows_link_to_each_other() {
    let diff = detected(
        "moved.rs",
        &format!("{SMALL}{BIG}"),
        &format!("{BIG}{SMALL}"),
        false,
    );
    assert_eq!(
        moved_rows(&diff),
        [
            ('-', 1, 6, true),
            ('-', 2, 6, false),
            ('-', 3, 6, false),
            ('+', 6, 1, true),
            ('+', 7, 1, false),
            ('+', 8, 1, false)
        ]
    );
}

#[test]
fn moves_follow_the_rows_the_line_diff_shows() {
    let edited = detected(
        "moved.rs",
        &format!("{SMALL}{BIG}"),
        &format!("{}{SMALL}", BIG.replace('4', "9")),
        false,
    );
    assert_eq!(
        moved_rows(&edited),
        [
            ('+', 2, 5, true),
            ('+', 4, 7, true),
            ('-', 5, 2, true),
            ('-', 7, 4, true)
        ]
    );
}

#[test]
fn a_move_whose_closing_brace_the_line_diff_pairs_still_links() {
    let big = long_big();
    let tail = "fn tail() {\n    finish(1);\n}\n";
    let diff = detected(
        "moved.rs",
        &format!("{SMALL}{big}{tail}"),
        &format!("{big}{}{SMALL}", tail.replace('1', "2")),
        false,
    );
    assert_eq!(
        moved_rows(&diff),
        [
            ('-', 1, 18, true),
            ('-', 2, 18, false),
            ('-', 3, 18, false),
            ('+', 18, 1, true),
            ('+', 19, 1, false)
        ]
    );
}

#[test]
fn moves_follow_rows_shown_with_ignore_whitespace() {
    let small = "fn small() {\n    x(1);\n    y(2);\n}\n";
    let other = "fn other() {\n    z(9);\n}\n";
    let old = format!("{small}{BIG}{other}");
    let new = format!("{}{other}{small}", BIG.replace("    ", "\t"));
    for (ignore_whitespace, removed_start, counterpart) in [(false, 5, 1), (true, 1, 9)] {
        let rows = moved_rows(&detected("moved.rs", &old, &new, ignore_whitespace));
        assert!(
            rows.contains(&('-', removed_start, counterpart, true)),
            "ignore_whitespace={ignore_whitespace}: {rows:?}"
        );
    }
}

#[test]
fn moves_are_found_across_grammars() {
    for (path, block, rest) in [
        (
            "moved.py",
            "def small():\n    x(1)\n",
            "def big():\n    a = 1\n    b = 2\n    c = 3\n",
        ),
        (
            "moved.json",
            "  {\"id\": 1, \"name\": \"small\"},\n",
            "  {\"id\": 2, \"name\": \"big\"},\n  {\"id\": 3, \"name\": \"tail\"},\n  {\"id\": 4, \"name\": \"end\"},\n",
        ),
        (
            "moved.dart",
            "void small() {\n  x(1);\n}\n",
            "void big() {\n  work(1);\n  work(2);\n  work(3);\n}\n",
        ),
        (
            "moved.swift",
            "func small() {\n    x(1)\n}\n",
            "func big() {\n    let a = 1\n    let b = 2\n    let c = 3\n}\n",
        ),
        (
            "moved.js",
            "function small() {\n  x(1);\n}\n",
            "function big() {\n  const a = 1;\n  const b = 2;\n  const c = 3;\n}\n",
        ),
    ] {
        let (old, new) = if path.ends_with(".json") {
            (
                format!("[\n{block}{rest}  {{}}\n]\n"),
                format!("[\n{rest}{block}  {{}}\n]\n"),
            )
        } else {
            (format!("{block}{rest}"), format!("{rest}{block}"))
        };
        let rows = moved_rows(&detected(path, &old, &new, false));
        assert!(
            rows.iter()
                .any(|&(sign, own, _, starts)| sign == '-' && own <= 2 && starts),
            "{path}: {rows:?}"
        );
    }
}

#[test]
fn nearby_reorders_have_no_moves() {
    let old = "fn f() {\n    alpha(1);\n    beta(2);\n}\n";
    let new = "fn f() {\n    beta(2);\n    alpha(1);\n}\n";
    assert!(compute_file_diff("swap.rs", old, new, false).may_have_moves());
    assert!(moved_rows(&detected("swap.rs", old, new, false)).is_empty());

    let first = "fun first() {\n    alpha(1); }\n";
    let second = "fun second() {\n    beta(2); }\n";
    let old = format!("{first}{second}");
    let new = format!("{second}{first}");
    let diff = detected("swap.kt", &old, &new, false);
    assert!(!MovedLines::find(&diff, &old, &new).unwrap().is_empty());
    assert!(moved_rows(&diff).is_empty());
}

#[test]
fn only_diffs_sharing_text_across_hunks_are_analyzed() {
    let big = long_big();
    for (new, expected) in [
        (format!("{big}{SMALL}"), true),
        (format!("{SMALL}{}", big.replace("v3", "w3")), false),
        (format!("{SMALL}{}", big.replace("    let", "\tlet")), false),
    ] {
        let diff = compute_file_diff("moved.rs", &format!("{SMALL}{big}"), &new, false);
        assert_eq!(diff.may_have_moves(), expected, "{new}");
    }
}

#[test]
fn unanalyzable_inputs_return_quickly_without_moves() {
    let line_count = 3_000_000;
    let huge = "x\n".repeat(line_count);
    let huge_new = format!("{huge}tail\n");
    let sample = "x\n".repeat(8);
    let mut collapsed = compute_file_diff("large.rs", &sample, &format!("{sample}tail\n"), false);
    for line in &mut collapsed.lines {
        if let Some(region) = &mut line.context_region {
            region.line_count = line_count as u32 - 3;
        } else {
            line.old_line_no = line.old_line_no.map(|n| n + line_count as u32 - 8);
            line.new_line_no = line.new_line_no.map(|n| n + line_count as u32 - 8);
        }
    }
    let nested = format!("{}0{}", "[".repeat(7_900), "]".repeat(7_900));
    let (nested_old, nested_new) = (format!("[{nested}, 1]\n"), format!("[{nested}, 2]\n"));
    let big = long_big();
    let (moved_old, broken_new) = (
        format!("{SMALL}{big}"),
        format!("{big}{SMALL}fn broken( {{}}\n"),
    );
    let others = [
        ("notes.txt", "a\nb\nc\n", "c\nb\na\n"),
        ("broken.rs", moved_old.as_str(), broken_new.as_str()),
        ("nested.json", nested_old.as_str(), nested_new.as_str()),
    ];
    let mut cases = vec![(collapsed, huge.as_str(), huge_new.as_str())];
    cases.extend(others.map(|(path, old, new)| {
        (
            crate::compute_file_diff_full_plain(path, old, new, false),
            old,
            new,
        )
    }));
    for (diff, old, new) in cases {
        let start = Instant::now();
        let found = MovedLines::find(&diff, old, new);
        assert!(
            start.elapsed() < Duration::from_millis(500),
            "{}",
            diff.path
        );
        assert!(found.unwrap_or_default().is_empty(), "{}", diff.path);
    }
}

#[test]
fn lexical_moves_include_the_declaration_header() {
    for (path, header, body, close) in [
        ("Main.kt", "fun helper(x: Int) {", "return x + 1", "}"),
        ("Main.cs", "int Helper(int x)\n{", "return x + 1;", "}"),
        ("Main.scala", "def helper(x: Int) = {", "x + 1", "}"),
        (
            "main.tf",
            "resource \"aws_s3_bucket\" \"logs\" {",
            "bucket = \"log-data\"",
            "}",
        ),
        (
            "Main.sol",
            "function helper(uint x) public returns (uint) {",
            "return x + 1;",
            "}",
        ),
        ("main.rb", "def helper(x)", "x + 1", "end"),
    ] {
        let block = format!("{header}\n{body}\n{close}\n");
        let rest = block
            .replace("helper", "second")
            .replace("Helper", "Second")
            .replace("logs", "other")
            .replace(body, &format!("{body}\n  {body}\n  {body}"));
        let old = format!("{block}{rest}");
        let new = format!("{rest}{block}");
        let rows = moved_rows(&detected(path, &old, &new, false));
        let counterpart = rest.lines().count() as u32 + 1;
        for offset in 0..block.lines().count() as u32 {
            assert!(
                rows.contains(&('-', 1 + offset, counterpart, offset == 0)),
                "{path}: {rows:?}"
            );
            assert!(
                rows.contains(&('+', counterpart + offset, 1, offset == 0)),
                "{path}: {rows:?}"
            );
        }
        if close == "}" {
            assert!(
                moved_rows(&detected(path, &old, &format!("{new}{{"), false)) == rows,
                "{path}"
            );
        }
    }
}

#[test]
fn lexical_paragraphs_can_move_but_a_lone_statement_cannot() {
    let rest = "SELECT id,\n       description,\n       created_at\nFROM events;\n\n";
    for (query, expected) in [
        ("SELECT name\nFROM users;\n\n", true),
        ("SELECT name FROM users;\n\n", false),
    ] {
        let old = format!("{query}{rest}");
        let new = format!("{rest}{query}");
        let diff = detected("query.sql", &old, &new, false);
        assert!(diff.may_have_moves());
        assert!(MovedLines::find(&diff, &old, &new).is_some());
        let rows = moved_rows(&diff);
        assert_eq!(rows.contains(&('-', 1, 6, true)), expected, "{rows:?}");
        if !expected {
            assert!(rows.is_empty(), "{rows:?}");
        }
    }
}

#[test]
fn lexical_document_moves_survive_embedded_syntax() {
    let prose = |i| {
        format!(
            "## Section {i}\n\nParagraph {i} contains a series of words for the section under discussion.\nMore words concerning the same subject in section {i}.\n\n"
        )
    };
    let xml = |i| {
        format!(
            "<section id=\"{i}\">\n{} {i}\n</section>\n\n",
            "a word in a sentence ".repeat(5)
        )
    };
    let sections: String = (1..800).map(prose).collect();
    for (path, block, rest, suffix, count) in [
        (
            "Cargo.toml",
            "[dev-dependencies]\nfoo = '1'\nbar = '2'\n\n",
            "[dependencies]\nserde = { version = '1', features = ['derive'] }\n\n[features]\na = []\nb = []\n\n",
            "",
            6,
        ),
        (
            "ci.yml",
            "  first:\n    runs-on: linux\n    steps:\n      - run: echo one\n      - run: echo two\n      - run: echo three\n",
            "  second:\n    runs-on: windows\n    steps:\n      - run: echo ${{ github.sha }}\n      - run: |\n          case \"$x\" in a) echo yes;; esac\n      - run: finish\n",
            "",
            12,
        ),
        ("README.md", &prose(0), &sections, "", 8),
        (
            "book.xml",
            &xml(0),
            &(1..650).map(xml).collect::<String>(),
            "",
            6,
        ),
        (
            "README.md",
            &prose(0),
            &(1..30).map(prose).collect::<String>(),
            "```rust\nimpl Foo {\n```\n",
            8,
        ),
    ] {
        let old = format!("{block}{rest}{suffix}");
        let new = format!("{rest}{block}{suffix}");
        let mut diff = crate::compute_file_diff_full(path, &old, &new, false);
        diff.detect_moves(&old, &new);
        let rows = moved_rows(&diff);
        assert_eq!(rows.len(), count, "{path}: {rows:?}");
    }
}

#[test]
fn ruby_method_moves_include_the_closing_end() {
    for inner in [
        "  x = if c\n    value\n  end",
        "  def f = answer",
        "  result.end",
        "  return if done",
        "  return unless done",
    ] {
        let block = format!("def helper\n{inner}\n  finish\nend\n");
        let rest = "def other\n  one\n  two\n  three\n  four\n  five\n  six\nend\n";
        let rows = moved_rows(&detected(
            "main.rb",
            &format!("{block}{rest}"),
            &format!("{rest}{block}"),
            false,
        ));
        assert_eq!(rows.len(), block.lines().count() * 2, "{inner}: {rows:?}");
    }
}

#[test]
fn heredoc_brackets_do_not_regroup_moves() {
    let block = "function message() {\n  return <<<TEXT\nplain text ( {\nTEXT;\n}\n";
    let rest =
        "function other() {\n  first();\n  second();\n  third();\n  fourth();\n  fifth();\n}\n";
    let rows = moved_rows(&detected(
        "main.php",
        &format!("<?php\n{block}{rest}"),
        &format!("<?php\n{rest}{block}"),
        false,
    ));
    for offset in 0..block.lines().count() as u32 {
        assert!(
            rows.contains(&('-', 2 + offset, 9, offset == 0)),
            "{rows:?}"
        );
    }
}

fn emphasized(diff: &FileDiff, side: DiffSpanStyle) -> String {
    diff.lines
        .iter()
        .filter(|line| line.style == side)
        .flat_map(|line| &line.spans)
        .filter(|span| span.style == side)
        .map(|span| span.text.as_str())
        .collect()
}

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
                    l.old_line_no,
                    l.new_line_no,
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

/// Changed rows that keep their color, without indentation.
fn colored(diff: &FileDiff) -> Vec<String> {
    diff.lines
        .iter()
        .filter(|line| line.is_changed() && !line.reflowed)
        .map(|line| {
            let sign = if line.style == DiffSpanStyle::Added {
                '+'
            } else {
                '-'
            };
            format!("{sign}{}", line.text().trim())
        })
        .collect()
}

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
