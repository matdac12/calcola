//! The window's geometry: where the text box, the results and the footer go,
//! and which line each result belongs to. No Windows code, so it is tested
//! anywhere. Sizes named `*_96` are pixels at 100% scaling.

const LEFT_96: i32 = 38;
const RIGHT_96: i32 = 38;
const TOP_96: i32 = 24;
const GAP_96: i32 = 16;
const FOOTER_96: i32 = 36;
const FONT_96: i32 = 15;
const ROW_96: i32 = 27;

/// The results column is at least this many characters, grows in steps (so the
/// text box is not resized at every keystroke) and takes at most this share of
/// the window.
const COLUMN_MIN_CHARS: usize = 12;
const COLUMN_STEP_CHARS: usize = 4;
const COLUMN_MAX_PERCENT: i32 = 55;

/// One wheel notch, as Windows reports it (`WHEEL_DELTA`).
const NOTCH: i32 = 120;
const LINES_PER_NOTCH: i32 = 3;

/// `value * numerator / denominator`, rounded down and never panicking.
fn ratio(value: i32, numerator: i32, denominator: i32) -> i32 {
    value
        .saturating_mul(numerator)
        .checked_div(denominator)
        .unwrap_or(0)
}

/// A 100% size at the given DPI.
pub fn scale(value_96: i32, dpi: u32) -> i32 {
    ratio(value_96, i32::try_from(dpi).unwrap_or(96), 96)
}

/// The font's em height in pixels.
pub fn font_px(dpi: u32) -> i32 {
    scale(FONT_96, dpi)
}

/// The space to add under a line of natural height `line_px` to get the row height.
pub fn space_after_px(line_px: i32, dpi: u32) -> i32 {
    scale(ROW_96, dpi).saturating_sub(line_px).max(0)
}

/// Pixels as twips, calibrated on a font known both as `font_px` and `font_twips`.
pub fn twips(px: i32, font_px: i32, font_twips: i32) -> i32 {
    ratio(px, font_twips, font_px)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub edit: Rect,
    /// Right of the text box, with the same top and height.
    pub results: Rect,
    pub footer: Rect,
}

/// `widest` is the length in characters of the longest result, and `char_px`
/// the width of one character of the monospace font.
pub fn layout(width: i32, height: i32, dpi: u32, widest: usize, char_px: i32) -> Layout {
    let left = scale(LEFT_96, dpi);
    let right = scale(RIGHT_96, dpi);
    let top = scale(TOP_96, dpi);
    let gap = scale(GAP_96, dpi);
    let footer = scale(FOOTER_96, dpi);

    let chars = widest
        .max(COLUMN_MIN_CHARS)
        .div_ceil(COLUMN_STEP_CHARS)
        .saturating_mul(COLUMN_STEP_CHARS);
    let column = i32::try_from(chars)
        .unwrap_or(i32::MAX)
        .saturating_mul(char_px)
        .min(ratio(width, COLUMN_MAX_PERCENT, 100))
        .max(0);

    let results_x = width.saturating_sub(right).saturating_sub(column);
    let h = height.saturating_sub(top).saturating_sub(footer).max(0);
    Layout {
        edit: Rect {
            x: left,
            y: top,
            w: results_x.saturating_sub(gap).saturating_sub(left).max(0),
            h,
        },
        results: Rect {
            x: results_x,
            y: top,
            w: column,
            h,
        },
        footer: Rect {
            x: 0,
            y: height.saturating_sub(footer),
            w: width,
            h: footer,
        },
    }
}

/// The lines to draw results for, each with its top relative to the text box.
///
/// `first` is the first visible line and `top_of` asks the text box where a
/// line starts (`None` past the last line). The line before `first` is included
/// because it can still be partly visible.
pub fn visible_rows(
    first: usize,
    height: i32,
    mut top_of: impl FnMut(usize) -> Option<i32>,
) -> Vec<(usize, i32)> {
    (first.saturating_sub(1)..)
        .map_while(|line| Some((line, top_of(line)?)))
        .take_while(|&(_, y)| y < height)
        .collect()
}

/// The room around a result inside its highlight.
const PILL_PAD_96: i32 = 8;

/// The highlight behind a result of `chars` characters, right-aligned in the
/// column, on the row starting `top` below the column.
pub fn pill(column: Rect, top: i32, line_px: i32, chars: usize, char_px: i32, dpi: u32) -> Rect {
    let pad = scale(PILL_PAD_96, dpi);
    let text = i32::try_from(chars)
        .unwrap_or(i32::MAX)
        .saturating_mul(char_px)
        .min(column.w);
    let above = pad / 4;
    Rect {
        x: column
            .x
            .saturating_add(column.w)
            .saturating_sub(text)
            .saturating_sub(pad),
        y: column.y.saturating_add(top).saturating_sub(above),
        w: text.saturating_add(pad.saturating_mul(2)),
        h: line_px.saturating_add(above.saturating_mul(2)),
    }
}

impl Rect {
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x
            && x < self.x.saturating_add(self.w)
            && y >= self.y
            && y < self.y.saturating_add(self.h)
    }
}

/// Turns a wheel movement into lines to scroll (positive is down), keeping what
/// is left over in `rest` for touchpads that send less than a notch at a time.
pub fn wheel_lines(rest: &mut i32, delta: i32) -> i32 {
    let per_line = NOTCH / LINES_PER_NOTCH;
    let total = rest.saturating_add(delta);
    let lines = total / per_line;
    *rest = total % per_line;
    lines.saturating_neg()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_box_and_the_results_never_overlap() {
        for dpi in [96, 120, 144, 192] {
            for width in [0, 100, 480, 2000] {
                let l = layout(width, 500, dpi, 40, scale(8, dpi));
                assert!(l.edit.w >= 0 && l.results.w >= 0);
                if l.edit.w > 0 {
                    assert!(l.edit.x + l.edit.w <= l.results.x);
                }
                assert!(l.results.w <= width * 55 / 100);
            }
        }
    }

    #[test]
    fn the_column_grows_in_steps() {
        let w = |widest| layout(1000, 500, 96, widest, 8).results.w;
        assert_eq!(w(0), w(12));
        assert_eq!(w(13), w(16));
        assert!(w(16) < w(17));
    }

    #[test]
    fn rows_follow_the_scroll_position() {
        // 100 lines of 27 px, scrolled so that line 10 starts 5 px above the top.
        let top_of = |line: usize| (line < 100).then(|| (line as i32 - 10) * 27 - 5);
        let rows = visible_rows(10, 60, top_of);
        assert_eq!(rows, [(9, -32), (10, -5), (11, 22), (12, 49)]);
        assert_eq!(
            visible_rows(0, 500, |l| (l < 2).then_some(0)),
            [(0, 0), (1, 0)]
        );
    }

    #[test]
    fn small_wheel_steps_add_up() {
        let mut rest = 0;
        assert_eq!(wheel_lines(&mut rest, -120), 3);
        assert_eq!(wheel_lines(&mut rest, 30), 0);
        assert_eq!(wheel_lines(&mut rest, 30), -1);
    }
}
