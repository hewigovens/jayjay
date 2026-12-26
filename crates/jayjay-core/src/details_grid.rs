const COLUMN_GAP: f32 = 24.;
const MAXIMUM_COLUMNS: u32 = 3;

/// One value of a change's details, in reading order, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetailsCell {
    pub width: f32,
    /// Keeps the identifiers in the same columns whatever comes before them.
    pub starts_line: bool,
    /// A person's email gives way before the columns do.
    pub can_shorten: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetailsPosition {
    pub line: u32,
    pub column: u32,
}

/// Where the details under a description go: aligned columns, as many as fit.
#[derive(Debug, Clone, PartialEq)]
pub struct DetailsGrid {
    /// One per cell.
    pub positions: Vec<DetailsPosition>,
    pub column_widths: Vec<f32>,
    pub column_gap: f32,
    /// The diff actions end the last line; otherwise they get a line of their own.
    pub actions_beside: bool,
}

impl DetailsGrid {
    pub fn new(cells: &[DetailsCell], width: f32, actions_width: f32, scale: f32) -> Self {
        let gap = COLUMN_GAP * scale;
        let fitting = |shortens: bool| {
            let mut grids: Vec<Self> = (2..=MAXIMUM_COLUMNS)
                .rev()
                .map(|columns| Self::with_columns(cells, columns, gap, shortens))
                .filter(|grid| grid.width() <= width)
                .collect();
            let beside = grids
                .iter()
                .position(|grid| grid.last_line_width(cells) + gap + actions_width <= width);
            if let Some(index) = beside {
                let mut grid = grids.swap_remove(index);
                grid.actions_beside = true;
                return Some(grid);
            }
            grids.into_iter().next()
        };
        fitting(false).or_else(|| fitting(true)).unwrap_or_else(|| {
            let mut grid = Self::with_columns(cells, 1, gap, false);
            for column in &mut grid.column_widths {
                *column = column.min(width);
            }
            grid
        })
    }

    fn with_columns(cells: &[DetailsCell], columns: u32, gap: f32, shortens: bool) -> Self {
        let mut positions = Vec::with_capacity(cells.len());
        let mut column_widths: Vec<f32> = Vec::new();
        let (mut line, mut column) = (0, 0);
        for cell in cells {
            if column == columns || (cell.starts_line && column > 0) {
                line += 1;
                column = 0;
            }
            positions.push(DetailsPosition { line, column });
            let width = if shortens && cell.can_shorten {
                0.
            } else {
                cell.width
            };
            match column_widths.get_mut(column as usize) {
                Some(widest) => *widest = widest.max(width),
                None => column_widths.push(width),
            }
            column += 1;
        }
        Self {
            positions,
            column_widths,
            column_gap: gap,
            actions_beside: false,
        }
    }

    fn last_line_width(&self, cells: &[DetailsCell]) -> f32 {
        let Some((position, cell)) = self.positions.last().zip(cells.last()) else {
            return 0.;
        };
        let column = position.column as usize;
        let before: f32 = self.column_widths[..column].iter().sum();
        before + column as f32 * self.column_gap + cell.width.min(self.column_widths[column])
    }

    fn width(&self) -> f32 {
        let gaps = self.column_widths.len().saturating_sub(1) as f32;
        self.column_widths.iter().sum::<f32>() + gaps * self.column_gap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Author, date, change, commit, parent and bookmark.
    const CELLS: [DetailsCell; 6] = [
        cell(200., false),
        cell(180., false),
        cell(250., true),
        cell(310., false),
        cell(80., false),
        cell(120., true),
    ];

    const fn cell(width: f32, starts_line: bool) -> DetailsCell {
        DetailsCell {
            width,
            starts_line,
            can_shorten: false,
        }
    }

    fn positions(grid: &DetailsGrid) -> Vec<(u32, u32)> {
        grid.positions
            .iter()
            .map(|at| (at.line, at.column))
            .collect()
    }

    #[test]
    fn values_share_columns_as_wide_as_their_widest_value() {
        let grid = DetailsGrid::new(&CELLS, 1100., 300., 1.);
        assert_eq!(
            positions(&grid),
            [(0, 0), (0, 1), (1, 0), (1, 1), (1, 2), (2, 0)]
        );
        assert_eq!(grid.column_widths, [250., 310., 80.]);
        assert!(grid.actions_beside);
    }

    #[test]
    fn a_narrower_pane_drops_columns_before_it_moves_the_actions() {
        // Without the bookmark, the parent ends the line the actions would share.
        let cells = &CELLS[..5];
        let two = DetailsGrid::new(cells, 1000., 300., 1.);
        assert_eq!(positions(&two), [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0)]);
        assert!(two.actions_beside);

        let below = DetailsGrid::new(&CELLS[..4], 700., 300., 1.);
        assert_eq!(
            (below.column_widths.len(), below.actions_beside),
            (2, false)
        );

        let one = DetailsGrid::new(cells, 240., 300., 1.);
        assert_eq!(
            (one.column_widths.as_slice(), one.actions_beside),
            ([240.].as_slice(), false)
        );
    }

    #[test]
    fn the_actions_only_need_room_after_the_last_line() {
        let grid = DetailsGrid::new(&CELLS, 700., 300., 1.);
        assert_eq!((grid.column_widths.len(), grid.actions_beside), (3, true));
    }

    #[test]
    fn a_long_email_shortens_before_the_columns_are_given_up() {
        let mut cells = CELLS;
        cells[0] = DetailsCell {
            can_shorten: true,
            ..cell(400., false)
        };
        let shortened = DetailsGrid::new(&cells, 600., 300., 1.);
        assert_eq!(shortened.column_widths, [250., 310.]);

        let whole = DetailsGrid::new(&cells, 760., 300., 1.);
        assert_eq!(whole.column_widths, [400., 310.]);
    }
}
