use unicode_width::UnicodeWidthStr;

pub fn duration_seconds(message: &str, has_action: bool) -> f64 {
    let words = message.split_whitespace().count() as f64;
    // Display columns account for unspaced text, including double-width Japanese and Chinese characters.
    let columns = message.width() as f64;
    let reading_time = (words / 3.0).max(columns / 18.0);
    reading_time.clamp(if has_action { 5.0 } else { 2.0 }, 8.0)
}

#[cfg(test)]
mod tests {
    use super::duration_seconds;

    #[test]
    fn actionable_notices_leave_time_to_reach_the_button() {
        assert_eq!(duration_seconds("Restored operation", false), 2.0);
        assert_eq!(duration_seconds("Restored operation", true), 5.0);
        assert_eq!(duration_seconds(&"Updated ".repeat(30), true), 8.0);
    }

    #[test]
    fn unspaced_messages_get_more_reading_time_as_they_grow() {
        for sentence in [
            "変更を作業コピーに移動しました。",
            "已将所选更改移到当前工作副本。",
        ] {
            let short = duration_seconds(sentence, false);
            let longer = duration_seconds(&sentence.repeat(3), false);
            assert!(longer > short && longer < 8.0);
            assert_eq!(duration_seconds(&sentence.repeat(10), false), 8.0);
        }
    }
}
