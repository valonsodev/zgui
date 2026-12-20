//! Preserved spaces in a wrapping paragraph.
mod support;

use std::sync::Arc;

use support::Fixture;
use zgui_geom::CssPx;
use zgui_text::{BreakRequest, ParagraphShaper};
use zgui_text_parley::Controls;
use zgui_text_style::{Direction, WhiteSpaceCollapse};

#[test]
fn pre_wrap_keeps_the_whole_space_sequence_on_the_first_line() {
    let (_, mut shaper) = support::shaper(Controls::Mark);
    for (word, direction) in [
        ("hello world", Direction::LeftToRight),
        ("ملف", Direction::RightToLeft),
    ] {
        let mut layout = |text: &str, width: f32| {
            let mut fixture = Fixture::new(text, direction);
            Arc::make_mut(&mut fixture.runs[0].style).white_space = WhiteSpaceCollapse::Preserve;
            let content = fixture.content();
            let mut shaped = shaper.shape(&content);
            shaper
                .break_lines(
                    &mut shaped,
                    &BreakRequest::new(&content, Some(CssPx(width))),
                )
                .geometry
        };
        let plain = layout(word, 500.0);
        let width = plain.lines[0].width.0 + 1.0;
        for spaces in [" ", "  ", "        "] {
            let spaced = format!("{word}{spaces}");
            let broken = layout(&spaced, width);
            assert_eq!(broken.lines.len(), 1);
            assert_eq!(broken.size.height, plain.size.height);
            let line = &broken.lines[0];
            assert_eq!(line.text, 0..spaced.len());
            assert!(line.width.0 > width);
            assert!(
                (line.width.0 - line.hanging.0 - width).abs() < 0.01,
                "{line:?}"
            );

            let next = layout(&format!("{spaced}{word}"), width);
            assert_eq!(next.lines[0].text, line.text);
            assert_eq!(next.lines[1].text.start, spaced.len());

            let enter = layout(&format!("{spaced}\n"), width);
            assert_eq!(enter.lines.len(), 2);
            assert!(enter.lines[1].text.is_empty());
        }
    }
}
