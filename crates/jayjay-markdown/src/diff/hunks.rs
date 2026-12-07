use std::hash::Hash;
use std::ops::Range;

use similar::{Algorithm, DiffTag, capture_diff_slices};

pub(super) const BLOCK_CONTEXT: usize = 1;
pub(super) const TABLE_ROW_CONTEXT: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkdownChangeKind {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DiffSegment {
    Context(Range<usize>),
    Collapsed(Range<usize>),
    Removed(Range<usize>),
    Added(Range<usize>),
    Replace(Range<usize>, Range<usize>),
}

/// Diff two key slices and collapse unchanged runs outside `context` items of a change.
pub(super) fn diff_segments<K: Eq + Hash>(
    old_keys: &[K],
    new_keys: &[K],
    context: usize,
) -> Vec<DiffSegment> {
    if old_keys.is_empty() && new_keys.is_empty() {
        return Vec::new();
    }
    if old_keys.is_empty() {
        return vec![DiffSegment::Added(0..new_keys.len())];
    }
    if new_keys.is_empty() {
        return vec![DiffSegment::Removed(0..old_keys.len())];
    }

    let ops = capture_diff_slices(Algorithm::Myers, old_keys, new_keys);
    let has_changes = ops.iter().any(|op| op.tag() != DiffTag::Equal);
    if !has_changes {
        return vec![DiffSegment::Collapsed(0..new_keys.len())];
    }

    let mut segments = Vec::with_capacity(ops.len() * 2);
    for (idx, op) in ops.iter().enumerate() {
        let (tag, old_range, new_range) = op.as_tag_tuple();
        match tag {
            DiffTag::Equal => {
                let has_prev = idx > 0;
                let has_next = idx + 1 < ops.len();
                let len = new_range.len();
                let lead = if has_prev { context.min(len) } else { 0 };
                let trail = if has_next {
                    context.min(len.saturating_sub(lead))
                } else {
                    0
                };
                let mid_start = new_range.start + lead;
                let mid_end = new_range.end - trail;
                if mid_start < mid_end {
                    if lead > 0 {
                        segments.push(DiffSegment::Context(new_range.start..mid_start));
                    }
                    segments.push(DiffSegment::Collapsed(mid_start..mid_end));
                    if trail > 0 {
                        segments.push(DiffSegment::Context(mid_end..new_range.end));
                    }
                } else if len > 0 {
                    segments.push(DiffSegment::Context(new_range));
                }
            }
            DiffTag::Delete => segments.push(DiffSegment::Removed(old_range)),
            DiffTag::Insert => segments.push(DiffSegment::Added(new_range)),
            DiffTag::Replace => segments.push(DiffSegment::Replace(old_range, new_range)),
        }
    }
    segments
}
