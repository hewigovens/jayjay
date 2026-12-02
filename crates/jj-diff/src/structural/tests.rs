use std::time::{Duration, Instant};

use super::moved_lines::MovedLines;
use crate::{DiffSpanStyle, FileDiff, MovedRow, compute_file_diff};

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
