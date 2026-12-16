use super::{detected, moved_rows};
use crate::structural::moved_lines::MovedLines;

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
