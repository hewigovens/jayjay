//! `jayjay review` without the app, for editor extensions to bundle.
fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let outcome = jayjay_core::run_review_command(&arguments);
    if outcome.is_error() {
        eprint!("{}", outcome.message);
    } else {
        print!("{}", outcome.message);
    }
    std::process::exit(outcome.exit_code);
}
