use super::*;

#[test]
fn fish_source_is_detected_and_highlighted() {
    let source =
        "# Greeting\nfunction greet\n    set name (whoami)\n    echo \"Hello\" $name\nend\n";
    let diff = compute_file_diff_full("conf.d/greet.fish", "", source, false);
    let spans: Vec<_> = diff.lines.iter().flat_map(|line| &line.spans).collect();

    for (text, token) in [
        ("# Greeting", SyntaxToken::Comment),
        ("function", SyntaxToken::Keyword),
        ("greet", SyntaxToken::Function),
        ("whoami", SyntaxToken::Function),
        ("\"Hello\"", SyntaxToken::StringLit),
        ("end", SyntaxToken::Keyword),
    ] {
        assert!(
            spans
                .iter()
                .any(|span| span.text == text && span.token == token),
            "Fish should highlight {text:?} as {token:?}: {spans:?}"
        );
    }
    assert_eq!(diff.language, "fish");
}

#[cfg(feature = "lang-typescript")]
#[test]
fn typescript_and_tsx_keep_javascript_highlights() {
    let source = "// Greeting\nfunction greet(name: string): string {\n    const count: number = 42;\n    return \"Hello\" + name + count;\n}\nfunction notify(): void {}\nvoid notify();\n";
    for path in ["greeting.ts", "greeting.tsx"] {
        let lines = highlight_file(path, source);
        let spans: Vec<_> = lines.iter().flatten().collect();
        for (text, token) in [
            ("// Greeting", SyntaxToken::Comment),
            ("const", SyntaxToken::Keyword),
            ("greet", SyntaxToken::Function),
            ("string", SyntaxToken::Type),
            ("42", SyntaxToken::Number),
            ("\"Hello\"", SyntaxToken::StringLit),
            ("return", SyntaxToken::Keyword),
        ] {
            assert!(
                spans
                    .iter()
                    .any(|span| span.text == text && span.token == token),
                "{path} should highlight {text:?} as {token:?}: {spans:?}"
            );
        }
        let void_tokens: Vec<_> = spans
            .iter()
            .filter(|span| span.text == "void")
            .map(|span| span.token)
            .collect();
        assert_eq!(
            void_tokens,
            [SyntaxToken::Type, SyntaxToken::Keyword],
            "{path}"
        );
    }
}

#[cfg(feature = "lang-typescript")]
#[test]
fn tsx_highlights_jsx_tags_and_attributes() {
    let lines = highlight_file(
        "view.tsx",
        "const view = <section title=\"Greeting\"><Widget /></section>;\n",
    );
    let spans: Vec<_> = lines.iter().flatten().collect();
    for (text, token) in [
        ("section", SyntaxToken::Tag),
        ("title", SyntaxToken::Attribute),
        ("\"Greeting\"", SyntaxToken::StringLit),
        ("Widget", SyntaxToken::Type),
    ] {
        assert!(
            spans
                .iter()
                .any(|span| span.text == text && span.token == token),
            "TSX should highlight {text:?} as {token:?}: {spans:?}"
        );
    }
}

#[test]
fn windows_build_and_script_sources_are_detected_and_highlighted() {
    for (path, language, source, tokens) in [
        (
            "scripts/greet.ps1",
            "powershell",
            "# Greeting\nfunction Get-Greeting {\n    param([string]$Name)\n    Write-Output \"Hello $Name\"\n}\n",
            &[
                SyntaxToken::Comment,
                SyntaxToken::Keyword,
                SyntaxToken::Variable,
                SyntaxToken::StringLit,
            ][..],
        ),
        (
            "BUILD.CMD",
            "batch",
            "@echo off\nREM Build\nset NAME=jayjay\nif exist out goto done\necho \"%NAME%\"\n:done\n",
            &[
                SyntaxToken::Comment,
                SyntaxToken::Keyword,
                SyntaxToken::Variable,
            ],
        ),
        (
            "setup.ini",
            "ini",
            "[core]\n; Defaults\neditor = vim\n",
            &[
                SyntaxToken::Comment,
                SyntaxToken::Type,
                SyntaxToken::Property,
            ],
        ),
        (
            "rex/lua/jayjay/init.lua",
            "lua",
            "-- Module\nlocal M = {}\nfunction M.setup(opts)\n  return opts.keys or \"none\"\nend\n",
            &[
                SyntaxToken::Comment,
                SyntaxToken::Keyword,
                SyntaxToken::Function,
                SyntaxToken::Variable,
                SyntaxToken::StringLit,
            ],
        ),
        (
            "src/CMakeLists.txt",
            "cmake",
            "# Targets\nif(WIN32)\n  add_executable(app main.cpp)\n  set(NAME \"app\")\nendif()\n",
            &[
                SyntaxToken::Comment,
                SyntaxToken::Keyword,
                SyntaxToken::Function,
                SyntaxToken::StringLit,
            ],
        ),
    ] {
        let diff = compute_file_diff_full(path, "", source, false);
        assert_eq!(diff.language, language, "{path}");
        let spans: Vec<_> = diff.lines.iter().flat_map(|line| &line.spans).collect();
        for token in tokens {
            assert!(
                spans.iter().any(|span| span.token == *token),
                "{language} should highlight {token:?}: {spans:?}"
            );
        }
    }
}

#[test]
fn spell_marked_comments_keep_the_comment_color() {
    for (path, source) in [
        ("App.swift", "// note\n"),
        ("query.sql", "-- note\n"),
        ("setup.ini", "; note\n"),
        ("app.cmake", "# note\n"),
    ] {
        let lines = highlight_file(path, source);
        assert!(
            lines[0]
                .iter()
                .any(|span| span.token == SyntaxToken::Comment),
            "{path}: {:?}",
            lines[0]
        );
    }
}

#[test]
fn lua_match_predicates_still_filter_captures() {
    let lines = highlight_file("main.zig", "const max_len = MAX;\n");
    let token = |text: &str| {
        lines[0]
            .iter()
            .find(|span| span.text == text)
            .map(|span| span.token)
    };
    assert_eq!(token("max_len"), Some(SyntaxToken::Variable));
    assert_eq!(token("MAX"), Some(SyntaxToken::Constant));
}

#[test]
fn xml_family_extensions_use_the_xml_grammar() {
    for path in [
        "App/App.csproj",
        "Base.lproj/Main.storyboard",
        "Info.plist",
        "Views/MainWindow.xaml",
        "Web.config",
        "Web.Release.config",
        "bin/MyApp.exe.config",
    ] {
        let diff =
            compute_file_diff_full(path, "", "<root attr=\"1\"><!-- note --></root>\n", false);
        assert_eq!(diff.language, "xml", "{path}");
        assert!(
            diff.lines[0]
                .spans
                .iter()
                .any(|span| span.token == SyntaxToken::Comment),
            "{path}"
        );
    }
    for path in ["config", "kernel/configs/tiny.config"] {
        assert_eq!(
            compute_file_diff_full(path, "", "CONFIG_FOO=y\n", false).language,
            "plaintext",
            "{path}"
        );
    }
}

#[test]
fn solidity_source_is_detected_and_highlighted() {
    let source = r#"// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;

contract Greeter {
    string public greeting = "Hello";
    function greet() external view returns (string memory) {
        return greeting;
    }
}
"#;
    let diff = compute_file_diff_full("contracts/Greeter.sol", "", source, false);
    assert_eq!(diff.language, "solidity");
    let spans: Vec<_> = diff.lines.iter().flat_map(|line| &line.spans).collect();
    for token in [
        SyntaxToken::Comment,
        SyntaxToken::Keyword,
        SyntaxToken::Type,
        SyntaxToken::StringLit,
    ] {
        assert!(
            spans.iter().any(|span| span.token == token),
            "solidity should highlight {token:?}"
        );
    }
}

#[test]
fn markdown_block_and_inline_structure_is_highlighted() {
    let source = "# JayJay\nRead **carefully**, open [the guide](https://example.com), and run `jj st`.\n\n```text\n**not emphasis**\n```\n";
    let lines = highlight_file("README.md", source);
    let spans: Vec<_> = lines.iter().flatten().collect();

    for (text, token) in [
        ("JayJay", SyntaxToken::Section),
        ("carefully", SyntaxToken::Keyword),
        ("the guide", SyntaxToken::Attribute),
        ("https://example.com", SyntaxToken::StringLit),
        ("jj st", SyntaxToken::StringLit),
    ] {
        assert!(
            spans
                .iter()
                .any(|span| span.text == text && span.token == token),
            "Markdown should highlight {text:?} as {token:?}: {spans:?}"
        );
    }
    assert!(
        lines[4].iter().all(|span| span.token == SyntaxToken::Plain),
        "fenced code content should not be parsed as Markdown inline syntax: {:?}",
        lines[4]
    );
}

#[test]
fn materialized_conflict_keeps_source_syntax_highlighting() {
    let source = r#"<<<<<<< Conflict 1 of 1
%%%%%%% Changes from base to side #1
-fn old_name() { println!("old"); }
+fn new_name() { println!("new"); }
+++++++ Contents of side #2
fn other_name() { println!("others"); }
>>>>>>> Conflict 1 of 1 ends
"#;

    let lines = highlight_file("src/main.rs", source);
    for line in [2, 3, 5] {
        assert!(
            lines[line]
                .iter()
                .any(|span| span.text == "fn" && span.token == SyntaxToken::Keyword),
            "conflict source line {line} should retain Rust syntax highlighting"
        );
    }
}

#[test]
fn base_relative_highlights_follow_the_displayed_source_lines() {
    let base = "fn greeting() {\n    print(\"base\")\n}\n";
    let source = "fn greeting() {\n    print(\"left\")\n    print(\"added\")\n}\n";

    let lines = highlight_file_against_base("conflict.swift", base, source);

    assert_eq!(lines.len(), source.lines().count());
    assert_eq!(
        lines
            .iter()
            .map(|line| line.new_line_no)
            .collect::<Vec<_>>(),
        vec![Some(1), Some(2), Some(3), Some(4),]
    );
    assert_eq!(
        lines.iter().map(|line| line.style).collect::<Vec<_>>(),
        vec![
            DiffSpanStyle::Context,
            DiffSpanStyle::Added,
            DiffSpanStyle::Added,
            DiffSpanStyle::Context,
        ]
    );
    assert!(
        lines[1]
            .spans
            .iter()
            .any(|span| span.text.contains("left") && span.style == DiffSpanStyle::Added),
        "modified words should keep their stronger Added highlight"
    );
    assert!(
        lines
            .iter()
            .flat_map(|line| &line.spans)
            .any(|span| span.token != SyntaxToken::Plain),
        "source diff highlighting should retain syntax tokens"
    );
}

#[test]
fn highlighted_lines_reassemble_to_source_text() {
    // The windowed highlight scan must not drop or duplicate bytes across the binary-search/take-while boundaries: each line's spans must rejoin to source.
    let src = "fn alpha() -> u32 { 1 }\nfn beta() -> u32 { 2 }\nfn gamma() -> u32 { 3 }\n";
    let diff = compute_file_diff("sample.rs", src, src, false);

    let src_lines: Vec<&str> = src.lines().collect();
    let context: Vec<&DiffLine> = diff
        .lines
        .iter()
        .filter(|line| line.style == DiffSpanStyle::Context)
        .collect();
    assert_eq!(context.len(), src_lines.len());

    for (line, expected) in context.iter().zip(src_lines.iter()) {
        let joined: String = line.spans.iter().map(|span| span.text.as_str()).collect();
        assert_eq!(
            &joined, expected,
            "spans must reassemble to the source line"
        );
        assert!(
            line.spans
                .iter()
                .any(|span| span.token != SyntaxToken::Plain),
            "rust source should carry syntax tokens"
        );
    }
}

#[test]
fn plain_full_diff_matches_highlighted_line_structure() {
    let old = "fn main() {\n    let x = 1;\n}\n";
    let new = "fn main() {\n    let x = 2;\n}\n";
    let highlighted = compute_file_diff_full("t.rs", old, new, false);
    let plain = compute_file_diff_full_plain("t.rs", old, new, false);
    assert_eq!(plain.lines.len(), highlighted.lines.len());
    for (plain_line, highlighted_line) in plain.lines.iter().zip(&highlighted.lines) {
        assert_eq!(
            (
                plain_line.old_line_no,
                plain_line.new_line_no,
                plain_line.style
            ),
            (
                highlighted_line.old_line_no,
                highlighted_line.new_line_no,
                highlighted_line.style
            )
        );
    }
    assert!(plain.lines.iter().all(|line| {
        line.spans
            .iter()
            .all(|span| span.token == SyntaxToken::Plain)
    }));
    assert!(highlighted.lines.iter().any(|line| {
        line.spans
            .iter()
            .any(|span| span.token != SyntaxToken::Plain)
    }));
}

#[test]
fn fluent_messages_terms_and_selectors_are_highlighted() {
    let source = "## Repository\n-brand = JayJay\nrepo-count = { $count ->\n        [one] One change\n       *[other] { NUMBER($count) } changes\n    }\n    .title = Open { -brand }\n";
    let diff = compute_file_diff_full("locales/en-US/repo.ftl", "", source, false);
    assert_eq!(diff.language, "fluent");
    let spans: Vec<_> = diff.lines.iter().flat_map(|line| &line.spans).collect();
    for (text, token) in [
        ("## Repository", SyntaxToken::Comment),
        ("-brand", SyntaxToken::Function),
        ("repo-count", SyntaxToken::Tag),
        ("$count", SyntaxToken::Variable),
        ("other", SyntaxToken::Property),
        ("NUMBER", SyntaxToken::Function),
        ("title", SyntaxToken::Attribute),
    ] {
        assert!(
            spans
                .iter()
                .any(|span| span.text == text && span.token == token),
            "Fluent should highlight {text:?} as {token:?}: {spans:?}"
        );
    }
}

#[test]
fn a_shebang_names_the_language_only_when_the_extension_does_not() {
    for (path, source, language) in [
        ("bin/changes", "#!/bin/sh\necho hi\n", "shell"),
        ("bin/changes", "#!/usr/bin/env lua\nprint(1)\n", "lua"),
        ("bin/changes", "#!/usr/bin/env Rscript\nprint(1)\n", "r"),
        (
            "bin/changes",
            "#!/usr/bin/env just --justfile\nbuild:\n",
            "just",
        ),
        (
            "bin/changes",
            "#! /usr/bin/env -S -u PYTHONPATH FOO=1 /usr/bin/python3.12 -u\nprint(1)\n",
            "python",
        ),
        ("bin/changes", "#!/usr/bin/env -u\nprint(1)\n", "plaintext"),
        (
            "bin/changes",
            "#!/usr/bin/env -S uv run --script\nprint(1)\n",
            "python",
        ),
        (
            "bin/changes",
            "#!/usr/bin/env nix-shell\n#! nix-shell -p jq\n#! nix-shell -i python3\nprint(1)\n",
            "python",
        ),
        (
            "bin/changes",
            "#!/usr/bin/env nix-shell\n#! nix-shell -p jq\necho hi\n",
            "shell",
        ),
        (
            "bin/changes",
            "#!/usr/bin/env nix-shell\n#! nix-shell -i perl\nprint 1;\n",
            "plaintext",
        ),
        (
            "bin/changes",
            "#!/usr/bin/env nix-shell\n\n#! other -i ruby\n#! nix-shell -i 'python3'\nprint(1)\n",
            "python",
        ),
        (
            "bin/changes",
            "#!/usr/bin/env nix-shell\n#! nix-shell -i\necho hi\n",
            "plaintext",
        ),
        (
            "bin/changes",
            "#!/usr/bin/env -S uv run runner --script\necho hi\n",
            "plaintext",
        ),
        ("bin/changes", "#!/usr/bin/perl\nprint 1;\n", "plaintext"),
        ("bin/changes", "echo hi\n#!/bin/sh\n", "plaintext"),
        ("bin/changes.py", "#!/bin/sh\necho hi\n", "python"),
    ] {
        let diff = compute_file_diff_full(path, "", source, false);
        assert_eq!(diff.language, language, "{path}: {source:?}");
    }
    let removed = compute_file_diff_full("bin/changes", "#!/bin/sh\necho hi\n", "", false);
    assert_eq!(removed.language, "shell");
    let lines = highlight_file("bin/changes", "#!/bin/sh\necho \"hi\"\n");
    assert!(
        lines[1]
            .iter()
            .any(|span| span.token == SyntaxToken::StringLit)
    );
}

#[test]
fn file_names_pick_a_grammar_only_where_the_format_is_certain() {
    let unit = "[Unit]\nDescription=Sync\n";
    for (path, source, language) in [
        ("flake.lock", "{}\n", "json"),
        ("ios/Podfile.lock", "PODS:\n", "yaml"),
        ("yarn.lock", "# yarn lockfile v1\n", "plaintext"),
        (".env.production", "A=1\n", "shell"),
        (".env.local.php", "<?php return [];\n", "php"),
        ("home/.zshrc", "export A=1\n", "shell"),
        ("notes.zshrc", "export A=1\n", "plaintext"),
        ("units/sync.service", unit, "ini"),
        ("mock/list.service", "[\n  1\n]\n", "plaintext"),
        (
            "avahi/ssh.service",
            "<?xml version=\"1.0\"?>\n<service-group/>\n",
            "plaintext",
        ),
        (
            "Report.command",
            "#!/usr/bin/env python3\nprint(1)\n",
            "python",
        ),
    ] {
        assert_eq!(
            crate::syntax::language_for(path, source),
            language,
            "{path}"
        );
    }
}

#[test]
fn cpp_keeps_the_highlights_it_shares_with_c() {
    let source = "#include <vector>\n// note\nclass Counter {\n    int count = 1;\n    const char* name = \"n\";\n};\n";
    let diff = compute_file_diff_full("src/counter.cpp", "", source, false);
    let spans: Vec<_> = diff.lines.iter().flat_map(|line| &line.spans).collect();
    for (text, token) in [
        ("// note", SyntaxToken::Comment),
        ("class", SyntaxToken::Keyword),
        ("int", SyntaxToken::Type),
        ("1", SyntaxToken::Number),
        ("\"n\"", SyntaxToken::StringLit),
    ] {
        assert!(
            spans
                .iter()
                .any(|span| span.text == text && span.token == token),
            "C++ should highlight {text:?} as {token:?}: {spans:?}"
        );
    }
}

const LEXICAL_SAMPLES: &[(&str, &str, &str, SyntaxToken)] = &[
    (
        "data.json",
        r#"{ "clé": true }"#,
        "\"clé\"",
        SyntaxToken::Property,
    ),
    (
        "pkg.toml",
        "[package]\nname = 'café'",
        "[package]",
        SyntaxToken::Type,
    ),
    ("ci.yml", "key: false", "false", SyntaxToken::Constant),
    (
        "prefs.ini",
        "[main]\nname = café",
        "café",
        SyntaxToken::StringLit,
    ),
    (
        "build.bat",
        "echo \"%NAME%\"",
        "%NAME%",
        SyntaxToken::Variable,
    ),
    (
        "Makefile",
        "target: $(OTHER)",
        "OTHER",
        SyntaxToken::Constant,
    ),
    (
        "build.cmake",
        "set(NAME \"${OTHER}\")",
        "${OTHER}",
        SyntaxToken::Variable,
    ),
    (
        "test.xml",
        "<tag value='x'>&amp;</tag>",
        "&amp;",
        SyntaxToken::Constant,
    ),
    (
        "test.sol",
        "bytes32 private data;",
        "bytes32",
        SyntaxToken::Type,
    ),
    (
        "main.kt",
        "val s = \"\"\"hé\n界\"\"\"",
        "\"\"\"hé\n界\"\"\"",
        SyntaxToken::StringLit,
    ),
    (
        "main.cs",
        "[Obsolete]\nclass Café {}",
        "[Obsolete]",
        SyntaxToken::Attribute,
    ),
    (
        "query.sql",
        "sElEcT 'l''été'",
        "'l''été'",
        SyntaxToken::StringLit,
    ),
    (
        "main.rb",
        "def café\n  :sí\nend",
        ":sí",
        SyntaxToken::StringLit,
    ),
    (
        "index.php",
        "#[Route]\nreturn $café;",
        "$café",
        SyntaxToken::Variable,
    ),
    (
        "Dockerfile",
        "  fRoM café\nRUN echo FROM",
        "fRoM",
        SyntaxToken::Keyword,
    ),
    (
        "api.proto",
        "message Café { string name = 1; }",
        "Café",
        SyntaxToken::Type,
    ),
    (
        "justfile",
        "set shell := ['sh']\nbuild-all:\n  echo café",
        "build-all",
        SyntaxToken::Function,
    ),
    (
        "main.dart",
        "final café = r'\\é';",
        "r'\\é'",
        SyntaxToken::StringLit,
    ),
    (
        "main.R",
        "café <- sum (TRUE, 2L)",
        "sum",
        SyntaxToken::Function,
    ),
    (
        "main.tf",
        "resource \"café\" \"x\" {}",
        "resource",
        SyntaxToken::Keyword,
    ),
    (
        "main.scala",
        "/* é /* x */ 界 */ val x = 1",
        "/* é /* x */ 界 */",
        SyntaxToken::Comment,
    ),
    (
        "query.gql",
        "query Get($café: ID!) { x }",
        "$café",
        SyntaxToken::Variable,
    ),
    (
        "theme.scss",
        "@mixin café($色) {}",
        "@mixin",
        SyntaxToken::Attribute,
    ),
    (
        "Jenkinsfile",
        "@Library('café')",
        "@Library",
        SyntaxToken::Attribute,
    ),
    (
        "doc.tex",
        "\\section{Café} % 界\n$x$",
        "\\section",
        SyntaxToken::Keyword,
    ),
];

#[test]
fn lexical_grammars_are_highlighted() {
    for &(path, source, expected, token) in LEXICAL_SAMPLES {
        let source = format!("{source}\n🌿 café\n");
        let language = crate::syntax::language_for(path, &source);
        let spans = crate::syntax::highlight(&source, language);
        let mut cursor = 0;
        let mut previous = None;
        for span in &spans {
            assert_eq!(span.start, cursor, "{path}");
            assert!(
                span.start < span.end && source.is_char_boundary(span.end),
                "{path}"
            );
            assert_ne!(previous, Some(span.token), "{path}");
            previous = Some(span.token);
            cursor = span.end;
        }
        assert_eq!(cursor, source.len(), "{path}");
        assert!(
            spans
                .iter()
                .any(|s| &source[s.start..s.end] == expected && s.token == token),
            "{path}: {spans:?}"
        );
        let diff = compute_file_diff_full(path, "", &source, false);
        assert!(
            diff.lines
                .iter()
                .flat_map(|l| &l.spans)
                .any(|s| s.token == token),
            "{path}"
        );
        assert_eq!(
            diff.lines.iter().map(DiffLine::text).collect::<Vec<_>>(),
            source.lines().collect::<Vec<_>>(),
            "{path}"
        );
    }
}

#[test]
fn lexical_delimiters_and_numbers_stop_at_the_next_token() {
    for (language, sample, expected) in [
        (
            "sql",
            "SeLeCt 'can''t' FROM t",
            &[
                ("SeLeCt", SyntaxToken::Keyword),
                ("'can''t'", SyntaxToken::StringLit),
                ("FROM", SyntaxToken::Keyword),
            ][..],
        ),
        (
            "csharp",
            "@\"é\"\"界\" + 0b10_01u32",
            &[
                ("@\"é\"\"界\"", SyntaxToken::StringLit),
                ("0b10_01u32", SyntaxToken::Number),
            ],
        ),
        (
            "kotlin",
            "0xAFL + 0o71 + 2.1e-3f",
            &[
                ("0xAFL", SyntaxToken::Number),
                ("0o71", SyntaxToken::Number),
                ("2.1e-3f", SyntaxToken::Number),
            ],
        ),
        (
            "dart",
            "/* x /* y */ z */ r'''\\界\né'''",
            &[
                ("/* x /* y */ z */", SyntaxToken::Comment),
                ("r'''\\界\né'''", SyntaxToken::StringLit),
            ],
        ),
        (
            "groovy",
            "'''one\n\\'two'''",
            &[
                ("\\'", SyntaxToken::Escape),
                ("two'''", SyntaxToken::StringLit),
            ],
        ),
        (
            "php",
            "#[Route]\n#[First, Second]\n# é",
            &[
                ("#[Route]", SyntaxToken::Attribute),
                ("#[First", SyntaxToken::Attribute),
                ("# é", SyntaxToken::Comment),
            ],
        ),
        (
            "ruby",
            "@café + $global + A::B",
            &[
                ("@café", SyntaxToken::Property),
                ("$global", SyntaxToken::Variable),
                ("B", SyntaxToken::Type),
            ],
        ),
        (
            "latex",
            "\\% $x$ % é",
            &[
                ("\\%", SyntaxToken::Keyword),
                ("$", SyntaxToken::Punctuation),
                ("% é", SyntaxToken::Comment),
            ],
        ),
        (
            "dockerfile",
            "run echo FROM",
            &[
                ("run", SyntaxToken::Keyword),
                (" echo FROM", SyntaxToken::Plain),
            ],
        ),
    ] {
        let spans = crate::syntax::highlight(sample, language);
        for &(text, token) in expected {
            assert!(
                spans
                    .iter()
                    .any(|s| &sample[s.start..s.end] == text && s.token == token),
                "{language}: {text:?} in {spans:?}"
            );
        }
    }
}

#[test]
fn nested_escape_captures_keep_the_escape_token() {
    let lines = highlight_file("justfile", "greeting := \"hi\\n\"\n");
    let escape = lines[0].iter().find(|span| span.text == "\\n");
    assert_eq!(escape.map(|span| span.token), Some(SyntaxToken::Escape));
}

#[test]
fn lexical_files_are_detected_by_name() {
    for (path, language) in [
        ("sample.hcl", "hcl"),
        ("sample.tf", "hcl"),
        ("sample.tfvars", "hcl"),
        ("sample.tofu", "hcl"),
        ("sample.scala", "scala"),
        ("sample.sc", "scala"),
        ("sample.sbt", "scala"),
        ("sample.graphql", "graphql"),
        ("sample.gql", "graphql"),
        ("sample.scss", "scss"),
        ("sample.sass", "scss"),
        ("sample.less", "scss"),
        ("sample.groovy", "groovy"),
        ("sample.gradle", "groovy"),
        ("sample.tex", "latex"),
        ("sample.latex", "latex"),
        ("sample.sty", "latex"),
        ("sample.cls", "latex"),
        ("ci/Jenkinsfile", "groovy"),
        ("Dockerfile", "dockerfile"),
        ("deploy/Dockerfile.dev", "dockerfile"),
        ("app.dockerfile", "dockerfile"),
        ("Containerfile", "dockerfile"),
        ("justfile", "just"),
        ("Justfile", "just"),
        (".justfile", "just"),
        ("infra/worker.just", "just"),
        ("api/v1/user.proto", "proto"),
        ("lib/main.dart", "dart"),
        ("analysis.R", "r"),
        ("analysis.r", "r"),
        ("infra/main.tf", "hcl"),
        ("infra/prod.tfvars", "hcl"),
        ("infra/app.hcl", "hcl"),
        ("infra/main.tofu", "hcl"),
        ("src/Main.scala", "scala"),
        ("build.sbt", "scala"),
        ("scripts/check.sc", "scala"),
        ("dockerfiles/README.md", "markdown"),
    ] {
        assert_eq!(crate::syntax::language_for(path, ""), language, "{path}");
    }
}

#[test]
fn markdown_fences_delegate_whole_bodies_and_preserve_offsets() {
    let source = "Résumé\r\n======\r\n\n~~~rs\n/* open\n界 */\nfn helper() {}\n~~~\n\n````sql\nSELECT 42\n```\n````\n";
    let spans = crate::syntax::highlight(source, "markdown");
    for (text, token) in [
        ("Résumé", SyntaxToken::Section),
        ("rs", SyntaxToken::StringLit),
        ("~~~", SyntaxToken::Punctuation),
        ("/* open\n界 */", SyntaxToken::Comment),
        ("fn", SyntaxToken::Keyword),
        ("SELECT", SyntaxToken::Keyword),
    ] {
        assert!(
            spans
                .iter()
                .any(|s| s.token == token && &source[s.start..s.end] == text),
            "{text}: {spans:?}"
        );
    }
}

fn assert_tokens(language: &str, source: &str, expected: &[(&str, SyntaxToken)]) {
    let spans = crate::syntax::highlight(source, language);
    for &(text, token) in expected {
        for (start, _) in source.match_indices(text) {
            assert!(
                spans
                    .iter()
                    .any(|s| s.start <= start && start + text.len() <= s.end && s.token == token),
                "{language}: {text:?} in {source:?} {spans:?}"
            );
        }
        assert!(source.contains(text));
    }
}

#[test]
fn ordinary_strings_respect_line_and_language_boundaries() {
    assert_tokens("php", "<p>Don't</p>", &[("Don't", SyntaxToken::Plain)]);
    assert_tokens(
        "php",
        "<?php // done ?>Don't\n<?php $x = 1;",
        &[("Don't", SyntaxToken::Plain), ("$x", SyntaxToken::Variable)],
    );

    for (lang, source, word, token) in [
        (
            "fluent",
            "a = won't\nb = Next\nc = Couldn't",
            "b",
            SyntaxToken::Tag,
        ),
        (
            "cmake",
            "set(MSG won't run)\nendif()",
            "run",
            SyntaxToken::Variable,
        ),
        (
            "yaml",
            "text: It's fast\nname: x",
            "name",
            SyntaxToken::Property,
        ),
        ("ini", "msg=Don't\n[core]", "[core]", SyntaxToken::Type),
        (
            "batch",
            "echo \"open\r\necho next",
            "echo",
            SyntaxToken::Keyword,
        ),
        (
            "php",
            "<p>Don't</p>\n<?php $x = 1; ?>",
            "$x",
            SyntaxToken::Variable,
        ),
        (
            "make",
            "PY=$(shell python -c \"print('%d')\")\nifeq (a,b)",
            "$(shell python -c \"print('%d')\")",
            SyntaxToken::Variable,
        ),
    ] {
        assert_tokens(lang, source, &[(word, token)]);
    }
}

#[test]
fn shell_words_scalars_and_recipe_headers() {
    for (lang, source) in [
        ("make", "target:\n\t"),
        ("just", "build target:\n  "),
        ("dockerfile", "RUN "),
    ] {
        assert_tokens(
            lang,
            &format!("{source}apt-get -y /var/lib/* && echo \"hi\" $HOME # end"),
            &[
                ("apt-get -y /var/lib/*", SyntaxToken::Plain),
                ("&&", SyntaxToken::Operator),
                ("\"hi\"", SyntaxToken::StringLit),
                ("$HOME", SyntaxToken::Variable),
                ("# end", SyntaxToken::Comment),
            ],
        );
    }
    assert_tokens(
        "dockerfile",
        "RUN echo \"prefix-${HOME}/x\"",
        &[("${HOME}", SyntaxToken::Variable)],
    );
    assert_tokens(
        "just",
        "x := 1\nbuild target:\n  echo {{ target }}",
        &[
            (":=", SyntaxToken::Operator),
            ("build", SyntaxToken::Function),
            ("{{ target }}", SyntaxToken::Variable),
        ],
    );
    assert_tokens(
        "yaml",
        "url: http://x/#/a # end\nuses: actions/checkout@v4\nok: true\nn: -42",
        &[
            ("http://x/#/a", SyntaxToken::StringLit),
            ("actions/checkout@v4", SyntaxToken::StringLit),
            ("# end", SyntaxToken::Comment),
            ("true", SyntaxToken::Constant),
            ("-42", SyntaxToken::Number),
        ],
    );
    assert_tokens(
        "yaml",
        "items: [actions/setup@v4, -12]\nrun: |\n  case a) # script",
        &[
            ("actions/setup@v4", SyntaxToken::StringLit),
            ("-12", SyntaxToken::Number),
            ("case a) # script", SyntaxToken::StringLit),
        ],
    );
    assert_tokens(
        "ini",
        "wrapper.path wrapper/dists",
        &[("wrapper/dists", SyntaxToken::StringLit)],
    );
    assert_tokens("yaml", "size: 0xff", &[("0xff", SyntaxToken::Number)]);
    assert_tokens(
        "ini",
        r"url=https\://services.gradle.org/wrapper/dists",
        &[(
            r"https\://services.gradle.org/wrapper/dists",
            SyntaxToken::StringLit,
        )],
    );
    assert_tokens(
        "fluent",
        "a = HTML (scripts run)",
        &[("HTML", SyntaxToken::Plain)],
    );
}

#[test]
fn batch_parameters_end_before_command_words() {
    assert_tokens(
        "batch",
        "for %%i do echo %%i",
        &[("do", SyntaxToken::Keyword)],
    );
    assert_tokens(
        "batch",
        "for %%i in (*.txt) do echo %%i\ncall %~dp0\\build.bat %* %1\necho 100% done & echo 50% more",
        &[
            ("%%i", SyntaxToken::Variable),
            ("in", SyntaxToken::Keyword),
            ("%~dp0", SyntaxToken::Variable),
            ("%*", SyntaxToken::Variable),
            ("%1", SyntaxToken::Variable),
            ("echo", SyntaxToken::Keyword),
        ],
    );
}

#[test]
fn markdown_emphasis_respects_word_and_list_boundaries() {
    assert_tokens(
        "markdown",
        "foo_bar_baz\n* item with *emphasis*",
        &[
            ("foo_bar_baz", SyntaxToken::Plain),
            ("* item with ", SyntaxToken::Plain),
            ("emphasis", SyntaxToken::Attribute),
        ],
    );
}

#[test]
fn language_specific_delimiters_preserve_the_following_code() {
    for (lang, source, word, token) in [
        (
            "scss",
            "background: url(http://x/a.png);",
            "http://x/a.png",
            SyntaxToken::StringLit,
        ),
        ("csharp", "[x, y],\n[Key] = v", "Key", SyntaxToken::Type),
        ("csharp", "[x, y],", "x", SyntaxToken::Variable),
        (
            "csharp",
            "$@\"one\nline\" + @$\"also\"\"here\"",
            "$@\"one\nline\"",
            SyntaxToken::StringLit,
        ),
        (
            "csharp",
            "@$\"also\"\"here\"",
            "@$\"also\"\"here\"",
            SyntaxToken::StringLit,
        ),
        (
            "toml",
            "p = 'C:\\dir\\' # end",
            "# end",
            SyntaxToken::Comment,
        ),
        (
            "toml",
            "a = [\n  [\"a\", 1],\n]",
            "\"a\"",
            SyntaxToken::StringLit,
        ),
        (
            "dockerfile",
            "RUN true \\\n    add-apt-repository ppa:x",
            "add-apt-repository",
            SyntaxToken::Plain,
        ),
        (
            "ruby",
            r#"s.gsub /"/, ''"#,
            r#"/"/"#,
            SyntaxToken::StringLit,
        ),
        ("ruby", "gsub(/\"/, '')", "/\"/", SyntaxToken::StringLit),
        (
            "cmake",
            "#[=[ one\ntwo ]=]\nset(x)",
            "two ]=]",
            SyntaxToken::Comment,
        ),
        (
            "sql",
            r"SELECT 'it\'s' FROM tbl",
            "FROM",
            SyntaxToken::Keyword,
        ),
    ] {
        assert_tokens(lang, source, &[(word, token)]);
    }
}

#[test]
fn yaml_list_scalar_ends_before_sibling_key() {
    for prefix in ["  - ", "  - - "] {
        let indent = " ".repeat(prefix.len());
        let source = format!("steps:\n{prefix}run: |\n{indent}  echo hi\n{indent}shell: bash");
        assert_tokens(
            "yaml",
            &source,
            &[
                ("echo hi", SyntaxToken::StringLit),
                ("shell", SyntaxToken::Property),
                ("bash", SyntaxToken::StringLit),
            ],
        );
    }
}

#[test]
fn yaml_structure_uses_punctuation() {
    assert_tokens(
        "yaml",
        "- one: |\n    line\n- two: >\n    more",
        &[
            ("-", SyntaxToken::Punctuation),
            ("|", SyntaxToken::Punctuation),
            (">", SyntaxToken::Punctuation),
        ],
    );
}

#[test]
fn sql_backslash_at_string_boundary() {
    for tail in [" ;", ",", " )", " \nSELECT", "   "] {
        let source = format!(r"SELECT 'O\'Reilly', 'C:\temp\'{tail}");
        assert_tokens(
            "sql",
            &source,
            &[
                ("'O\\'Reilly'", SyntaxToken::StringLit),
                (r"'C:\temp\'", SyntaxToken::StringLit),
            ],
        );
        let spans = crate::syntax::highlight(&source, "sql");
        assert!(
            spans
                .iter()
                .any(|s| s.token == SyntaxToken::StringLit && s.end == source.len() - tail.len())
        );
    }
    assert_tokens(
        "sql",
        "SELECT * FROM t WHERE a LIKE '%\\_%' ESCAPE '\\';\nSELECT 1;\nSELECT 'x';",
        &[
            ("SELECT", SyntaxToken::Keyword),
            ("'x'", SyntaxToken::StringLit),
        ],
    );
}

#[test]
fn markdown_unmatched_openers_on_a_long_line() {
    let source = "*a ".repeat(20_000);
    let start = std::time::Instant::now();
    let spans = crate::syntax::highlight(&source, "markdown");
    let elapsed = start.elapsed();
    assert!(
        elapsed < std::time::Duration::from_millis(500),
        "{elapsed:?}"
    );
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].token, SyntaxToken::Plain);
}

#[test]
fn just_triple_strings_span_lines() {
    for delimiter in ["\"\"\"", "'''"] {
        let ending = if delimiter.starts_with('\'') {
            "raw\\"
        } else {
            "third"
        };
        let literal = format!("{delimiter}first\n# second\n{ending}{delimiter}");
        let source = format!("message := {literal}\nnext := 2");
        assert_tokens(
            "just",
            &source,
            &[
                (&literal, SyntaxToken::StringLit),
                ("next", SyntaxToken::Variable),
            ],
        );
    }
}

#[test]
fn lexical_mapping_names_and_values_have_distinct_roles() {
    for (language, source, expected) in [
        (
            "json",
            r#"{"true":true,"n":42}"#,
            &[
                ("\"true\"", SyntaxToken::Property),
                ("42", SyntaxToken::Number),
            ][..],
        ),
        (
            "toml",
            "[[a.b]]\na.\"b\" = { 123-key = false }",
            &[
                ("[[a.b]]", SyntaxToken::Type),
                ("\"b\"", SyntaxToken::Property),
                ("123-key", SyntaxToken::Property),
                ("false", SyntaxToken::Constant),
            ],
        ),
        (
            "yaml",
            "a: {nested key: FALSE, 'b': 42}",
            &[
                ("nested key", SyntaxToken::Property),
                ("'b'", SyntaxToken::Property),
                ("FALSE", SyntaxToken::Constant),
            ],
        ),
        (
            "ini",
            "[section]\nkey.with-dash: true\nlong key = 42",
            &[
                ("[section]", SyntaxToken::Type),
                ("key.with-dash", SyntaxToken::Property),
                ("long key", SyntaxToken::Property),
                ("true", SyntaxToken::Constant),
            ],
        ),
        (
            "xml",
            "<node id='a&amp;b'>&amp;</node>",
            &[
                ("node", SyntaxToken::Tag),
                ("id", SyntaxToken::Property),
                ("&amp;", SyntaxToken::Constant),
            ],
        ),
        (
            "fluent",
            "-term = value\nmsg = { -reference } { other }",
            &[
                ("-term", SyntaxToken::Tag),
                ("-reference", SyntaxToken::Function),
                ("msg", SyntaxToken::Tag),
                ("other", SyntaxToken::Tag),
            ],
        ),
        (
            "markdown",
            "# First\nSecond\n---\n\\*literal",
            &[
                ("First", SyntaxToken::Section),
                ("Second", SyntaxToken::Section),
                ("\\*", SyntaxToken::Escape),
            ],
        ),
    ] {
        assert_tokens(language, source, expected);
    }
}

#[test]
fn lexical_fields_are_distinct_from_their_receivers() {
    for (language, source, field) in [
        ("csharp", "enum Mode { Enabled, Disabled }", "Enabled"),
        ("dart", "model?.field", "field"),
        ("kotlin", "class C { val field = obj.value }", "field"),
        ("scala", "obj.field", "field"),
        ("scss", ".button { color: red; }", "color"),
        ("hcl", "enabled = true", "enabled"),
        ("solidity", "struct Pair { uint256 field; }", "field"),
        ("proto", "message A { string field = 1; }", "field"),
        ("php", "$obj->field", "field"),
        ("ruby", "@@field = nil", "@@field"),
        ("sql", "SELECT t.field FROM items AS t", "field"),
        ("dockerfile", "ENV field=value", "field"),
        (
            "dockerfile",
            "RUN --mount=type=cache,target=/go echo ready",
            "target",
        ),
    ] {
        assert_tokens(language, source, &[(field, SyntaxToken::Property)]);
    }
}

#[test]
fn escape_spans_preserve_the_surrounding_string() {
    for language in [
        "json", "yaml", "toml", "fluent", "cmake", "just", "solidity", "csharp", "dart", "groovy",
        "kotlin", "proto", "scala", "php", "r", "ruby", "graphql", "hcl", "scss",
    ] {
        let source = if language == "fluent" {
            r#"message = { "界\"é" }"#
        } else {
            r#""界\"é""#
        };
        assert_tokens(
            language,
            source,
            &[
                ("\"界", SyntaxToken::StringLit),
                (r#"\""#, SyntaxToken::Escape),
                ("é\"", SyntaxToken::StringLit),
            ],
        );
    }
    let adjacent = r#""é\n\té""#;
    let pieces: Vec<_> = crate::syntax::highlight(adjacent, "json")
        .into_iter()
        .map(|span| (&adjacent[span.start..span.end], span.token))
        .collect();
    assert_eq!(
        pieces,
        [
            ("\"é", SyntaxToken::StringLit),
            (r"\n", SyntaxToken::Escape),
            (r"\t", SyntaxToken::Escape),
            ("é\"", SyntaxToken::StringLit)
        ]
    );
    for (language, source) in [
        ("toml", r#"'a\n'"#),
        ("just", r#"'a\n'"#),
        ("yaml", r#"'a''b\n'"#),
        ("dart", r#"r"\n""#),
        ("r", r#"r"--(a"\n)--""#),
        ("csharp", r#"@"a""b\n""#),
        ("csharp", r#""""a\n""""#),
        ("kotlin", r#""""a\n""""#),
        ("scala", r#""""a\n""""#),
        ("sql", r#"'a''b\n'"#),
        ("graphql", r#""""a\n""""#),
    ] {
        assert_tokens(language, source, &[(source, SyntaxToken::StringLit)]);
    }
    assert_tokens(
        "json",
        r#""é\u754c!""#,
        &[
            (r"\u754c", SyntaxToken::Escape),
            ("!\"", SyntaxToken::StringLit),
        ],
    );
}

#[test]
fn named_constants_and_numeric_literals_keep_distinct_kinds() {
    for (language, value) in [
        ("cmake", "OFF"),
        ("json", "null"),
        ("toml", "nan"),
        ("yaml", "TRUE"),
        ("ini", "false"),
        ("solidity", "true"),
        ("csharp", "null"),
        ("dart", "true"),
        ("groovy", "null"),
        ("kotlin", "null"),
        ("proto", "false"),
        ("scala", "true"),
        ("php", "null"),
        ("ruby", "nil"),
        ("r", "NA_real_"),
        ("sql", "NULL"),
        ("graphql", "null"),
        ("hcl", "false"),
        ("scss", "true"),
        ("just", "false"),
    ] {
        let source = match language {
            "ini" | "toml" => format!("key = {value}\nn = 42"),
            "yaml" => format!("key: {value}\nn: 42"),
            _ => format!("[{value}, 42]"),
        };
        assert_tokens(
            language,
            &source,
            &[(value, SyntaxToken::Constant), ("42", SyntaxToken::Number)],
        );
    }
}

#[test]
fn fluent_references_require_a_placeable() {
    assert_tokens(
        "fluent",
        "msg = Hello, world\nother = Delete (permanently) -later\nref = { message }\nchoice = { $n ->\n   *[other] Empty, undescribed { item }\n}",
        &[
            ("world", SyntaxToken::Plain),
            ("permanently", SyntaxToken::Plain),
            ("-later", SyntaxToken::Plain),
            ("message", SyntaxToken::Tag),
            ("undescribed", SyntaxToken::Plain),
            ("item", SyntaxToken::Tag),
        ],
    );
}

#[test]
fn docker_pairs_preserve_quoted_values() {
    for instruction in ["ENV", "ARG", "LABEL"] {
        let source =
            format!(r#"{instruction} JAVA_OPTS="-Dfoo=bar" SECOND=2 SINGLE='a=b' KEY=value"#);
        assert_tokens(
            "dockerfile",
            &source,
            &[
                ("JAVA_OPTS", SyntaxToken::Property),
                ("SECOND", SyntaxToken::Property),
                ("SINGLE", SyntaxToken::Property),
                ("KEY", SyntaxToken::Property),
                ("2", SyntaxToken::Plain),
                ("value", SyntaxToken::Plain),
                (r#""-Dfoo=bar""#, SyntaxToken::StringLit),
                ("'a=b'", SyntaxToken::StringLit),
            ],
        );
        let spans = crate::syntax::lex::scan(&source, "dockerfile", false).unwrap();
        for value in [r#""-Dfoo=bar""#, "'a=b'"] {
            assert!(
                spans
                    .iter()
                    .any(|s| s.token == SyntaxToken::StringLit && &source[s.start..s.end] == value)
            );
        }
    }
    assert_tokens(
        "dockerfile",
        "ENV KEY legacy MORE=value",
        &[
            ("KEY", SyntaxToken::Property),
            ("MORE=value", SyntaxToken::Plain),
        ],
    );
}

#[test]
fn class_headers_end_before_unrelated_declarations() {
    assert_tokens(
        "kotlin",
        "data class P(val field: Int)\nfun f(arg: Int) { val local = arg }",
        &[
            ("field", SyntaxToken::Property),
            ("arg", SyntaxToken::Variable),
            ("local", SyntaxToken::Variable),
        ],
    );
    for source in [
        "val c = Foo::class\nfun g(param: Int) {}",
        "val c = Foo.class\nfun g(param: Int) {}",
        "class Empty\n/* next declaration */ fun g(param: Int) {}",
    ] {
        assert_tokens("kotlin", source, &[("param", SyntaxToken::Variable)]);
    }
    assert_tokens(
        "kotlin",
        "class C(\nval field: Int\n)\n{ val member = 1 }",
        &[
            ("field", SyntaxToken::Property),
            ("member", SyntaxToken::Property),
        ],
    );
    assert_tokens(
        "csharp",
        "void F<T>() where T : class, IDisposable {}",
        &[("IDisposable", SyntaxToken::Type)],
    );
    assert_tokens(
        "scala",
        "case class P(field: Int)\ndef f(param: Int) = param",
        &[("param", SyntaxToken::Variable)],
    );
}

#[test]
fn cmake_constants_require_conventional_uppercase() {
    for word in ["n", "y", "N", "Y", "on", "no", "ignore", "true", "Off"] {
        assert_tokens(
            "cmake",
            &format!("foreach({word} 1 2 3)"),
            &[(word, SyntaxToken::Variable)],
        );
    }
    for word in ["ON", "OFF", "TRUE", "FALSE", "YES", "NO", "NOTFOUND"] {
        assert_tokens(
            "cmake",
            &format!("if({word})"),
            &[(word, SyntaxToken::Constant)],
        );
    }
}
