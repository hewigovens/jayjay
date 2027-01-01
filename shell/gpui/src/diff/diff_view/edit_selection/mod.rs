mod group_coverage;
mod span_mapping;

pub(crate) use group_coverage::selection_covers_whole_change_group;
pub(crate) use span_mapping::display_span_to_diff_edit_spans;

#[cfg(test)]
mod tests;
