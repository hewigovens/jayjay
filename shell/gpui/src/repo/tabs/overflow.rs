use std::ops::Range;

/// The run of `count` tabs that fits `capacity` slots, shifted just far enough to keep the active tab on the strip.
pub(super) fn visible_tabs(count: usize, active: usize, capacity: usize) -> Range<usize> {
    let capacity = capacity.max(1);
    if count <= capacity {
        return 0..count;
    }
    let start = (active + 1).saturating_sub(capacity);
    start..start + capacity
}

#[cfg(test)]
mod tests {
    use super::visible_tabs;

    #[test]
    fn overflow_keeps_the_active_tab_visible() {
        assert_eq!(visible_tabs(3, 2, 5), 0..3);
        assert_eq!(visible_tabs(9, 0, 5), 0..5);
        assert_eq!(visible_tabs(9, 4, 5), 0..5);
        assert_eq!(visible_tabs(9, 5, 5), 1..6);
        assert_eq!(visible_tabs(9, 8, 5), 4..9);
        assert_eq!(visible_tabs(9, 8, 0), 8..9);
    }
}
