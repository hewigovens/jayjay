use super::Mark;
use crate::types::{DiffLine, DiffSpanStyle};

pub(super) struct RowMask {
    pub(super) text: String,
    pub(super) marks: Vec<Mark>,
    pub(super) replaced: bool,
}

impl RowMask {
    /// Rewritten lines share stray names and punctuation. Emphasis helps only where both sides keep most of what their surviving lines hold.
    pub(super) fn are_rewritten(masks: &[Self], rows: &[DiffLine]) -> bool {
        [DiffSpanStyle::Removed, DiffSpanStyle::Added]
            .into_iter()
            .any(|side| {
                let (changed, total) = rows
                    .iter()
                    .zip(masks)
                    .filter(|(line, _)| line.style == side)
                    .map(|(_, mask)| mask.changed())
                    .filter(|(changed, total)| changed != total)
                    .fold((0, 0), |sum, row| (sum.0 + row.0, sum.1 + row.1));
                changed * 4 > total
            })
    }

    pub(super) fn into_marks(mut self) -> Vec<Mark> {
        let (changed, total) = self.changed();
        // The row color already says a whole line is new or gone.
        if !self.replaced && changed == total {
            self.marks.fill(Mark::Unchanged);
        }
        self.marks
    }

    fn changed(&self) -> (usize, usize) {
        self.text
            .bytes()
            .zip(&self.marks)
            .filter(|(byte, _)| !byte.is_ascii_whitespace())
            .fold((0, 0), |(changed, total), (_, mark)| {
                (changed + usize::from(*mark == Mark::Changed), total + 1)
            })
    }
}
