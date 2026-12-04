//! The white space at the end of a line, which hangs past the line's edge in text that wraps.

mod support;

use std::sync::Arc;

use support::Fixture;
use zgui_geom::CssPx;
use zgui_text::{BreakRequest, LineGeometry, ParagraphShaper, TextGeometry};
use zgui_text_parley::Controls;
use zgui_text_style::{Direction, TextStyle, WrapMode};

/// The lines of `text` broken at `width`, in one direction and wrap mode.
fn lines(text: &str, direction: Direction, wrap: WrapMode, width: f32) -> Vec<LineGeometry> {
    broken(text, direction, wrap, width).lines.clone()
}

/// The geometry of `text` broken at `width`, in one direction and wrap mode.
fn broken(text: &str, direction: Direction, wrap: WrapMode, width: f32) -> Arc<TextGeometry> {
    let (_fonts, mut shaper) = support::shaper(Controls::Mark);
    let mut fixture = Fixture::new(text, direction);
    let style = TextStyle {
        wrap_mode: wrap,
        ..(*fixture.runs[0].style).clone()
    };
    fixture.runs[0].style = Arc::new(style);
    let content = fixture.content();
    let mut shaped = shaper.shape(&content);
    let broken = shaper.break_lines(
        &mut shaped,
        &BreakRequest::new(&content, Some(CssPx(width))),
    );
    broken.geometry
}

/// The advance of `text` on one line that is wide enough for it.
fn advance(text: &str) -> f32 {
    lines(text, Direction::LeftToRight, WrapMode::NoWrap, 10_000.0)[0]
        .width
        .0
}

#[test]
fn the_space_at_the_end_of_a_wrapped_line_hangs() {
    let word = advance("abc");
    let spaced = advance("abc ");
    // The width holds the word and not the space after it, so the space has nowhere to go.
    let lines = lines(
        "abc def",
        Direction::LeftToRight,
        WrapMode::Wrap,
        word + 1.0,
    );
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, 0..4, "the space stays on the first line");
    assert_eq!(lines[0].width, CssPx(spaced));
    assert!(
        (lines[0].hanging.0 - (spaced - word)).abs() < 0.01,
        "the space hangs: {lines:?}"
    );
    assert_eq!(lines[1].hanging, CssPx(0.0), "the last line ends in a word");
}

#[test]
fn nothing_hangs_in_text_that_does_not_wrap() {
    let lines = lines("abc ", Direction::LeftToRight, WrapMode::NoWrap, 10.0);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].width.0 > 10.0, "the line overflows");
    assert_eq!(lines[0].hanging, CssPx(0.0));
}

#[test]
fn in_right_to_left_text_the_space_hangs_past_the_left_edge() {
    let text = "ملف تقرير";
    let first = lines("ملف", Direction::RightToLeft, WrapMode::Wrap, 10_000.0)[0]
        .width
        .0;
    let lines = lines(text, Direction::RightToLeft, WrapMode::Wrap, first + 1.0);
    assert_eq!(lines.len(), 2);
    let hanging = lines[0].hanging.0;
    assert!(
        (lines[0].width.0 - hanging - first).abs() < 0.01,
        "the space hangs, and only the space: {lines:?}"
    );
    assert!(
        lines[0].offset.0 < 0.0,
        "the line starts left of the edge, by the space: {lines:?}"
    );
}

#[test]
fn a_space_that_hangs_at_the_end_of_the_text_adds_no_line() {
    // The engine breaks after the space and adds an empty line. A browser adds none: the space
    // hangs, and the caret stays after it at the end of the line.
    let width = advance("abc def") + 1.0;
    let fits = broken("abc def", Direction::LeftToRight, WrapMode::Wrap, width);
    let spaced = broken("abc def ", Direction::LeftToRight, WrapMode::Wrap, width);
    assert_eq!(spaced.lines.len(), 1, "{spaced:?}");
    assert_eq!(spaced.lines[0].text, 0..8);
    assert_eq!(spaced.size.height, fits.size.height, "the paragraph grew");
    // The next character starts the next line.
    let next = lines("abc def x", Direction::LeftToRight, WrapMode::Wrap, width);
    assert_eq!(next.len(), 2);
}

#[test]
fn a_forced_break_at_the_end_still_ends_in_an_empty_line() {
    let lines = lines("abc\n", Direction::LeftToRight, WrapMode::Wrap, 1_000.0);
    assert_eq!(
        lines.len(),
        2,
        "the caret after the break has a line to go to"
    );
    assert!(lines[1].text.is_empty());
}
