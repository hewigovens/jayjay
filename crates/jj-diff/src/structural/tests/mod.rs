mod emphasis;
mod lexical_moves;
mod moves;
mod reflow;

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
                ('-', line.old_line_position?.number())
            } else {
                ('+', line.new_line_position?.number())
            };
            Some((sign, own, counterpart_line.number(), starts_block))
        })
        .collect()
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
