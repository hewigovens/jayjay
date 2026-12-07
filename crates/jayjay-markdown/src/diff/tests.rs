use super::*;
use crate::MarkdownImages;

#[test]
fn html_diff_collapses_far_unchanged_blocks_and_highlights_changes() {
    let old = "# Title\n\nIntro paragraph.\n\nMiddle one.\n\nMiddle two.\n\nOld target.\n\nTail one.\n\nTail two.\n\nTail three.\n";
    let new = "# Title\n\nIntro paragraph.\n\nMiddle one.\n\nMiddle two.\n\nNew target.\n\nTail one.\n\nTail two.\n\nTail three.\n";

    let html = render_markdown_diff_fragment(old, new, MarkdownImages::Local);

    assert!(html.contains("<details class=\"md-diff-collapsed\"><summary>3 unchanged sections</summary>"));
    assert!(html.contains("<details class=\"md-diff-collapsed\"><summary>2 unchanged sections</summary>"));
    assert!(html.contains("<p>Middle two.</p>"));
    assert!(html.contains("<div class=\"md-diff-block md-diff-removed\"><p>Old target.</p></div>"));
    assert!(html.contains("<div class=\"md-diff-block md-diff-added\"><p>New target.</p></div>"));
    assert!(html.contains("<p>Tail one.</p>"));
}

#[test]
fn html_diff_renders_deleted_markdown_file_as_removed_blocks() {
    let html = render_markdown_diff_html("# Goodbye\n\nRemoved body.\n", "");
    assert!(html.contains("md-diff-removed"));
    assert!(html.contains("Goodbye"));
    assert!(html.contains("Removed body."));
}

#[test]
fn html_diff_renders_added_markdown_file_as_added_blocks() {
    let html = render_markdown_diff_html("", "# Hello\n\nNew body.\n");
    assert!(html.contains("md-diff-added"));
    assert!(html.contains("Hello"));
    assert!(html.contains("New body."));
}

#[test]
fn html_diff_resolves_reference_links_from_unchanged_parts() {
    let old = "Intro.\n\nA.\n\nB.\n\nRead [old docs][ref].\n\n[ref]: https://example.com/guide\n";
    let new = "Intro.\n\nA.\n\nB.\n\nRead [new docs][ref].\n\n[ref]: https://example.com/guide\n";

    let html = render_markdown_diff_fragment(old, new, MarkdownImages::Local);
    assert!(html.contains("<a href=\"https://example.com/guide\">new docs</a>"));
    assert!(html.contains("<a href=\"https://example.com/guide\">old docs</a>"));
}

#[test]
fn html_diff_diffs_table_rows_and_collapses_unchanged_rows() {
    let mut old_rows = vec!["| key | val |".to_owned(), "| --- | --- |".to_owned()];
    let mut new_rows = old_rows.clone();
    for i in 1..=10 {
        old_rows.push(format!("| row-{i} | {i} |"));
        if i == 6 {
            new_rows.push("| row-6 | 999 |".to_owned());
        } else {
            new_rows.push(format!("| row-{i} | {i} |"));
        }
    }

    let html = render_markdown_diff_fragment(
        &old_rows.join("\n"),
        &new_rows.join("\n"),
        MarkdownImages::Local,
    );
    assert!(html.contains("<thead><tr><th>key</th><th>val</th></tr></thead>"));
    assert!(html.contains("<tr class=\"md-diff-removed\"><td>row-6</td><td>6</td></tr>"));
    assert!(html.contains("<tr class=\"md-diff-added\"><td>row-6</td><td>999</td></tr>"));
    assert!(html.contains("3 unchanged rows"));
    assert!(html.contains("2 unchanged rows"));
    assert!(html.contains("<td>row-4</td>"));
    assert!(html.contains("<td>row-8</td>"));
}

#[test]
fn document_diff_builds_collapsed_sections_and_table_row_diffs() {
    let old = "# Top\n\nOne.\n\nTwo.\n\nThree.\n\nOld.\n";
    let new = "# Top\n\nOne.\n\nTwo.\n\nThree.\n\nNew.\n";
    let doc = MarkdownDiffDocument::diff(old, new);

    assert_eq!(doc.sections().len(), 4);
    assert!(matches!(
        &doc.sections()[0],
        MarkdownDiffSection::Collapsed { blocks } if blocks.len() == 3
    ));
    assert!(matches!(
        &doc.sections()[1],
        MarkdownDiffSection::Block {
            kind: MarkdownChangeKind::Context,
            ..
        }
    ));
    assert!(matches!(
        &doc.sections()[2],
        MarkdownDiffSection::Block {
            kind: MarkdownChangeKind::Removed,
            ..
        }
    ));
    assert!(matches!(
        &doc.sections()[3],
        MarkdownDiffSection::Block {
            kind: MarkdownChangeKind::Added,
            ..
        }
    ));
}

#[test]
fn document_diff_empty_inputs_return_empty() {
    assert!(MarkdownDiffDocument::diff("", "   \n").is_empty());
    assert!(render_markdown_diff_html("", "  ").is_empty());
}

#[test]
fn html_diff_keeps_raw_html_div_balanced_and_does_not_leak_highlight() {
    let old = "<div align=\"center\">\n\n# Old Name\n\n</div>\n\nFollowing paragraph.\n";
    let new = "<div align=\"left\">\n\n# Old Name\n\n</div>\n\nFollowing paragraph.\n";

    let html = render_markdown_diff_fragment(old, new, MarkdownImages::Local);
    let opens = html.matches("<div").count();
    let closes = html.matches("</div>").count();
    assert_eq!(opens, closes, "div tags must stay balanced: {html}");
    assert!(
        html.ends_with("<p>Following paragraph.</p>"),
        "following context paragraph must stay outside changed div wrapper: {html}"
    );
}

#[test]
fn html_diff_detects_inline_formatting_changes_inside_tables() {
    let old = "| col |\n| --- |\n| value |\n";
    let new = "| col |\n| --- |\n| **value** |\n";

    let html = render_markdown_diff_fragment(old, new, MarkdownImages::Local);
    assert!(html.contains("<tr class=\"md-diff-removed\"><td>value</td></tr>"), "{html}");
    assert!(
        html.contains("<tr class=\"md-diff-added\"><td><strong>value</strong></td></tr>"),
        "{html}"
    );
    assert!(!html.contains("unchanged row"), "{html}");
}

#[test]
fn html_diff_deduplicates_heading_ids_across_blocks() {
    let old = "## Usage\n\nBody.\n\n## Usage\n\nOld.\n";
    let new = "## Usage\n\nBody.\n\n## Usage\n\nNew.\n";

    let html = render_markdown_diff_fragment(old, new, MarkdownImages::Local);
    assert!(html.contains("id=\"usage\""), "{html}");
    assert!(html.contains("id=\"usage-2\""), "{html}");
}
