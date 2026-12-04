//! Reading the line boxes out of a broken layout.

use smallvec::SmallVec;
use zgui_geom::{CssPx, Point, Size};
use zgui_text::{BrokenParagraph, InlineBoxPlacement, LineGeometry, TextGeometry};

use crate::shape::brush::SlotBrush;

/// Where a line starts, with a negative leading kept.
///
/// The engine clamps a negative leading to zero for `block_min_coord`. CSS keeps it: a line height
/// tighter than the face puts the glyphs outside the line box, above and below alike. The engine
/// quantizes, so it rounds the ascent and the descent and gives the smaller half of the leading to
/// the space above, and this repeats that arithmetic.
pub(crate) fn top(metrics: &parley::LineMetrics) -> f32 {
    let ascent = metrics.ascent.round();
    let descent = metrics.descent.round();
    let above = ((metrics.line_height - (ascent + descent)) * 0.5).floor();
    metrics.baseline - ascent - above
}

/// The lines and the box they fill, plus where the atomic inlines landed.
///
/// # Where a line actually starts
///
/// A line's start edge is two numbers, not one. The engine's alignment offset is where alignment
/// and indent put the line inside the width it was broken into; its minimum inline coordinate is
/// where that width itself begins, which is anywhere but zero as soon as the line was banded around
/// a float. Everything inside the engine that positions anything — glyph runs, inline boxes, cursor
/// geometry — adds the two, and reporting only the first leaves a line's box at the paragraph's
/// edge while its glyphs sit correctly beside the float.
///
/// # Why the two walks are not one
///
/// The engine offers two iterators over a line. One yields its runs; the other yields *positioned
/// items*, which means it cuts every run into style-uniform glyph runs and therefore walks every
/// glyph on the line. Measured over a long paragraph, computing line boxes over the second costs
/// four times what the line break itself costs, and the first costs nothing measurable.
///
/// The item walk is only *needed* when the context actually holds an atomic inline, because that
/// is the only thing whose position cannot be read any other way. So it is taken when there is one
/// and not otherwise, which for body text and for every label in a component library means never.
///
/// `prefix` is how many bytes of directional control the engine's string carries in front of the
/// caller's, and it is subtracted from every range reported here: a line range is an index into the
/// string the caller generated, which never held those bytes.
///
/// `wraps` is whether the paragraph wraps. Only then does the white space at the end of a line
/// hang.
pub(crate) fn read(
    layout: &parley::Layout<SlotBrush>,
    has_boxes: bool,
    prefix: usize,
    wraps: bool,
) -> BrokenParagraph {
    let count = shown(layout);
    let mut lines = Vec::with_capacity(count);
    let mut boxes: SmallVec<[InlineBoxPlacement; 2]> = SmallVec::new();
    for (index, line) in layout.lines().take(count).enumerate() {
        lines.push(line_box(&line, prefix, wraps, layout.is_rtl()));
        if has_boxes {
            collect_boxes(&line, index, &mut boxes);
        }
    }
    BrokenParagraph {
        geometry: std::sync::Arc::new(TextGeometry {
            lines,
            size: Size::new(CssPx(layout.width()), CssPx(height(layout, count))),
            is_rtl: layout.is_rtl(),
        }),
        boxes,
    }
}

/// How many of the engine's lines are real.
///
/// When white space at the very end of the text hangs, the engine breaks after it and adds one
/// empty line, as if the space had wrapped. A browser adds no line there: the space hangs on the
/// line it ends, and the caret stays at the end of that line. So that last line is left out. An
/// empty last line after a forced break is a real line, where the caret goes after the break, and
/// so is a last line that holds only an inline box.
pub(crate) fn shown(layout: &parley::Layout<SlotBrush>) -> usize {
    let count = layout.len();
    if count < 2 {
        return count;
    }
    let (Some(last), Some(before)) = (layout.get(count - 1), layout.get(count - 2)) else {
        return count;
    };
    // A line holding only an inline box has no text either.
    let empty = last.text_range().is_empty()
        && !last
            .items()
            .any(|item| matches!(item, parley::PositionedLayoutItem::InlineBox(_)));
    if empty && before.break_reason() == parley::BreakReason::Regular {
        count - 1
    } else {
        count
    }
}

/// The height of the first `count` lines.
fn height(layout: &parley::Layout<SlotBrush>, count: usize) -> f32 {
    let left_out: f32 = layout
        .lines()
        .skip(count)
        .map(|line| line.metrics().line_height)
        .sum();
    layout.height() - left_out
}

/// One line's box, in the caller's string.
fn line_box(
    line: &parley::Line<'_, SlotBrush>,
    prefix: usize,
    wraps: bool,
    rtl: bool,
) -> LineGeometry {
    let metrics = line.metrics();
    LineGeometry {
        text: without_prefix(line.text_range(), prefix),
        top: CssPx(top(metrics)),
        baseline: CssPx(metrics.baseline),
        height: CssPx(metrics.line_height),
        width: CssPx(metrics.advance),
        offset: CssPx(metrics.offset + metrics.inline_min_coord),
        hanging: CssPx(match (wraps, rtl) {
            (false, _) => 0.0,
            (true, false) => metrics.trailing_whitespace,
            (true, true) => trailing_white_space(line),
        }),
    }
}

/// The advance of the white space at the logical end of a line.
///
/// The engine measures this itself, but for a right-to-left run it looks at the run's logical
/// start, so it reports zero for the space a right-to-left line ends in. This reads the clusters
/// instead. It runs only for a right-to-left paragraph that wraps.
fn trailing_white_space(line: &parley::Line<'_, SlotBrush>) -> f32 {
    let mut clusters: SmallVec<[(usize, f32, bool); 16]> = SmallVec::new();
    for run in line.runs() {
        for cluster in run.clusters() {
            clusters.push((
                cluster.text_range().start,
                cluster.advance(),
                cluster.source_char().is_whitespace(),
            ));
        }
    }
    clusters.sort_unstable_by_key(|(start, _, _)| *start);
    clusters
        .iter()
        .rev()
        .take_while(|(_, _, white)| *white)
        .map(|(_, advance, _)| advance)
        .sum()
}

/// Writes how many items each line of `layout` holds into `out`.
pub(crate) fn items(layout: &parley::Layout<SlotBrush>, out: &mut SmallVec<[u32; 4]>) {
    out.clear();
    out.extend(
        layout
            .lines()
            .map(|line| u32::try_from(line.len()).unwrap_or(u32::MAX)),
    );
}

/// Whether [`read`] of the freshly broken `layout` would return `last`, bit for bit.
///
/// The check is exact only when the caller makes sure that:
///
/// - neither this pass nor the pass of `last` is banded;
/// - neither pass is justified, so every cluster keeps its shaped advance;
/// - the inline boxes have the widths and heights the pass of `last` used.
///
/// The engine places a box from the line's offset, its baseline and the advances of the items
/// before it on the line. The line boxes hold the offset and the baseline. Equal text ranges and
/// equal item counts per line (`items`, from the pass of `last`) put the same items, boxes
/// included, on each line.
///
/// `has_boxes` is whether this pass reads the boxes; it must agree with `last`.
pub(crate) fn unchanged(
    layout: &parley::Layout<SlotBrush>,
    last: &BrokenParagraph,
    items: &[u32],
    has_boxes: bool,
    prefix: usize,
    wraps: bool,
) -> bool {
    let geometry = &last.geometry;
    let count = shown(layout);
    if geometry.lines.len() != count
        || items.len() != layout.len()
        || has_boxes == last.boxes.is_empty()
        || geometry.is_rtl != layout.is_rtl()
        || !same_bits(geometry.size.width, CssPx(layout.width()))
        || !same_bits(geometry.size.height, CssPx(height(layout, count)))
    {
        return false;
    }
    layout
        .lines()
        .zip(&geometry.lines)
        .zip(items)
        .all(|((line, kept), &count)| {
            same_line(&line_box(&line, prefix, wraps, layout.is_rtl()), kept)
                && u32::try_from(line.len()).ok() == Some(count)
        })
}

/// Whether two line boxes are equal bit for bit.
fn same_line(a: &LineGeometry, b: &LineGeometry) -> bool {
    a.text == b.text
        && same_bits(a.top, b.top)
        && same_bits(a.baseline, b.baseline)
        && same_bits(a.height, b.height)
        && same_bits(a.width, b.width)
        && same_bits(a.offset, b.offset)
        && same_bits(a.hanging, b.hanging)
}

/// Whether two lengths are equal bit for bit, which tells `0.0` from `-0.0`.
fn same_bits(a: CssPx, b: CssPx) -> bool {
    a.0.to_bits() == b.0.to_bits()
}

/// One engine range, moved back into the string the caller generated.
///
/// The first line's range starts inside the directional prefix, which is a character the caller's
/// string does not have: it starts at zero there rather than at a negative offset, because the
/// first byte of the caller's text is the first byte that line covers.
fn without_prefix(range: core::ops::Range<usize>, prefix: usize) -> core::ops::Range<usize> {
    range.start.saturating_sub(prefix)..range.end.saturating_sub(prefix)
}

/// Appends the atomic inlines that landed on one line.
///
/// The corner reported is the box's *real* top-left corner. That is not a conversion: the engine
/// places an inline box with its bottom edge on the baseline, so the top edge it computes is the
/// distance the box was declared to have above the baseline — which is exactly where the real box
/// starts once the alignment shift has been folded into that declared height.
fn collect_boxes(
    line: &parley::Line<'_, SlotBrush>,
    index: usize,
    out: &mut SmallVec<[InlineBoxPlacement; 2]>,
) {
    for item in line.items() {
        let parley::PositionedLayoutItem::InlineBox(placed) = item else {
            continue;
        };
        out.push(InlineBoxPlacement {
            id: placed.id,
            origin: Point::new(CssPx(placed.x), CssPx(placed.y)),
            line: index,
        });
    }
}
