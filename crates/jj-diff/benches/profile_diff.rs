use std::hint::black_box;
use std::time::Instant;

use jj_diff::{
    ColumnCount, ContextExpansion, DiffSpanStyle, ExpandableDiff, FileDiff, LineCount, SyntaxToken,
    build_side_by_side_rows, compute_file_diff, compute_file_diff_full, highlight_file,
    wrap_diff_lines, wrap_sbs_rows,
};

#[cfg(feature = "hotpath-alloc")]
#[global_allocator]
static ALLOCATOR: hotpath::CountingAllocator = hotpath::CountingAllocator::new();

fn main() {
    let args: Vec<_> = std::env::args()
        .skip(1)
        .filter(|arg| arg != "--bench")
        .collect();
    let scenario = match args.as_slice() {
        [] => "cold",
        [scenario]
            if matches!(
                scenario.as_str(),
                "cold" | "warm" | "edits" | "expand" | "wrap" | "sbs" | "highlight"
            ) =>
        {
            scenario.as_str()
        }
        _ => panic!("usage: profile_diff [cold|warm|edits|expand|wrap|sbs|highlight]"),
    };

    if scenario == "highlight" {
        run_highlight_bench();
        return;
    }

    let mut lines: Vec<_> = (0..6000)
        .map(|i| {
            format!(
                "let value_{i}: u32 = {i} + 1; // a long comment to exercise wrapping at eighty display columns"
            )
        })
        .collect();
    let old = lines.join("\n") + "\n";
    let edit_spacing = if scenario == "edits" { 20 } else { 6000 };
    let edited_lines = LineCount::from_len(6000 / edit_spacing);
    for i in (edit_spacing / 2..6000).step_by(edit_spacing) {
        lines[i] = format!("let value_{i}: u32 = 9999 + 2; // changed");
    }
    let new = lines.join("\n") + "\n";
    drop(lines);

    // Prepare warm state before collecting measurements; cold runs start in a fresh process.
    let prepared = match scenario {
        "cold" => None,
        "wrap" | "sbs" => Some(compute_file_diff_full("large.rs", &old, &new, false)),
        _ => Some(compute_file_diff("large.rs", &old, &new, false)),
    };
    if let Some(diff) = &prepared {
        check_diff(diff, edited_lines);
    }

    #[cfg(feature = "hotpath")]
    let _profile = hotpath::HotpathGuardBuilder::new("profile_diff")
        .percentiles(&[50.0, 95.0])
        .functions_limit(0)
        .build();

    let started = Instant::now();
    match scenario {
        "cold" => check_diff(
            &black_box(compute_file_diff("large.rs", &old, &new, false)),
            edited_lines,
        ),
        "warm" | "edits" => {
            for _ in 0..100 {
                black_box(compute_file_diff("large.rs", &old, &new, false));
            }
        }
        "expand" => {
            let diff = prepared.unwrap();
            let initial_len = diff.lines.len();
            let region = diff
                .lines
                .iter()
                .filter_map(|line| line.context_region)
                .max_by_key(|region| region.line_count)
                .expect("fixture has collapsed context");
            assert!(region.line_count > LineCount::new(1000));
            let mut expandable = ExpandableDiff::new(diff, old, new);
            for step in 1..=100 {
                let result = expandable
                    .expand(
                        region.id,
                        ContextExpansion::ShowMore {
                            line_count: LineCount::new(10),
                        },
                    )
                    .unwrap();
                assert_eq!(result.inserted.count(), LineCount::new(10));
                assert_eq!(result.diff.lines.len(), initial_len + step * 10);
                black_box(result);
            }
        }
        "wrap" => {
            let diff = prepared.unwrap();
            assert_eq!(diff.lines.len(), 6001);
            for _ in 0..100 {
                let wrapped = wrap_diff_lines(&diff.lines, ColumnCount::new(80), ColumnCount::ZERO);
                assert!(wrapped.len() > diff.lines.len());
                black_box(wrapped);
            }
        }
        "sbs" => {
            let diff = prepared.unwrap();
            assert_eq!(diff.lines.len(), 6001);
            for cols in (40..=89).chain((40..=89).rev()) {
                let cols = ColumnCount::new(cols);
                let rows = build_side_by_side_rows(&diff.lines);
                assert_eq!(rows.len(), 6000);
                let wrapped = wrap_sbs_rows(&rows, cols, cols, ColumnCount::ZERO);
                assert!(wrapped.len() > rows.len());
                black_box(wrapped);
            }
        }
        _ => unreachable!(),
    }
    eprintln!("{scenario}: workload elapsed {:?}", started.elapsed());
}

fn run_highlight_bench() {
    let cases = [
        (
            "sample.rs",
            "pub fn compute(value: u32) -> u32 {\n    let doubled = value * 2;\n    // keep comment\n    doubled + 1\n}\n"
                .repeat(200),
        ),
        (
            "sample.ts",
            "export function greet(name: string, count: number): string {\n  // note\n  return `${name}: ${count + 1}`;\n}\n"
                .repeat(200),
        ),
        (
            "sample.json",
            format!(
                "{{\n{}\n  \"end\": true\n}}\n",
                (0..400)
                    .map(|i| format!("  \"key_{i}\": {{ \"count\": {i}, \"ok\": true }},"))
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
        ),
        (
            "README.md",
            "# Heading\n\nRead **carefully** and run `jj st`.\n\n```rs\nfn demo(x: i32) -> i32 { x + 1 }\n```\n\n"
                .repeat(120),
        ),
        (
            "Main.kt",
            "class Greeter(val name: String) {\n    // note\n    fun greet(n: Int): String = \"Hello $name #$n\"\n}\n"
                .repeat(200),
        ),
        (
            "query.sql",
            "-- note\nSELECT u.id, u.name FROM users u WHERE u.active = TRUE AND u.score > 10;\n"
                .repeat(200),
        ),
    ];

    for (path, source) in &cases {
        let cold_start = Instant::now();
        let cold = highlight_file(path, source);
        let cold_elapsed = cold_start.elapsed();
        assert!(
            cold.iter()
                .flatten()
                .any(|span| span.token != SyntaxToken::Plain),
            "{path} produced no syntax tokens"
        );

        let iters = 10u32;
        let warm_start = Instant::now();
        for _ in 0..iters {
            black_box(highlight_file(path, source));
        }
        let warm_per_file = warm_start.elapsed() / iters;
        let mb_per_s = (source.len() as f64 / (1024.0 * 1024.0)) / warm_per_file.as_secs_f64();
        eprintln!(
            "{path:<12} {:>6} B | cold {:>7.2} ms | warm {:>7.2} ms | {:>6.2} MB/s",
            source.len(),
            cold_elapsed.as_secs_f64() * 1000.0,
            warm_per_file.as_secs_f64() * 1000.0,
            mb_per_s,
        );
    }
}

fn check_diff(diff: &FileDiff, edited_lines: LineCount) {
    assert_eq!(
        diff.lines
            .iter()
            .filter(|line| matches!(line.style, DiffSpanStyle::Added | DiffSpanStyle::Removed))
            .count(),
        edited_lines.to_usize() * 2
    );
    assert!(
        diff.lines
            .iter()
            .flat_map(|line| &line.spans)
            .any(|span| span.token != SyntaxToken::Plain)
    );
}
