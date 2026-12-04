//! The real text engine over the faces it ships with its own tests.
//!
//! Some lines only the real engine produces: one holding two directions, or one holding nothing but
//! its own break. The faces are the two the text engine's tests ship, never whatever fonts the
//! machine happens to have, so a number asserted against them is a property of the faces and not
//! of the runner.

use std::sync::Arc;

use zgui_edit::LineMap;
use zgui_geom::CssPx;
use zgui_scene::PaintSlot;
use zgui_text::{BreakRequest, FontSource, ParagraphContent, ParagraphShaper, StyledRun, TextMap};
use zgui_text_parley::{Controls, FontSystem, FontSystemOptions, Shaper};
use zgui_text_style::{
    Direction, FamilyName, FontFamilyList, GenericFamily, ParagraphStyle, TextAlign, TextStyle,
};

/// Where the shipped faces live.
///
/// They belong to the text engine's own tests and are the only faces checked into the workspace.
/// Reading them from there is better than a second copy of a megabyte of font binary whose only
/// purpose would be to avoid a relative path.
const FONTS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../zgui-text-parley/tests/fonts"
);

/// Reads one of the shipped faces.
fn face(file: &str) -> Arc<dyn AsRef<[u8]> + Send + Sync> {
    let path = format!("{FONTS}/{file}");
    Arc::new(std::fs::read(&path).unwrap_or_else(|error| panic!("reading {path}: {error}")))
}

/// A shaper over the two shipped faces and nothing the machine contributes.
fn shaper() -> Shaper {
    let system = Arc::new(FontSystem::new(FontSystemOptions::registered_only()));
    system
        .register(face("NotoSans-Regular.ttf"), None)
        .expect("the Latin face registers");
    system
        .register(face("NotoSansArabic-Regular.ttf"), None)
        .expect("the Arabic face registers");
    Shaper::with_controls(system, Controls::Mark)
}

/// The style naming the shipped faces.
fn style() -> TextStyle {
    TextStyle {
        family: FontFamilyList::from_iter([
            FamilyName::Named(zgui_interned::Ident::new("Noto Sans Arabic")),
            FamilyName::Named(zgui_interned::Ident::new("Noto Sans")),
            FamilyName::Generic(GenericFamily::SansSerif),
        ]),
        size: CssPx(16.0),
        ..TextStyle::initial()
    }
}

/// The line map of `text` laid out in one base direction, at a width it fits.
pub(crate) fn laid_out(text: &str, direction: Direction) -> LineMap {
    let mut map = TextMap::new();
    map.push(0..text.len(), 0, 0);
    let runs = vec![StyledRun {
        text: 0..text.len(),
        style: Arc::new(style()),
        brush: PaintSlot(0),
    }];
    let paragraph = ParagraphStyle {
        direction,
        align: TextAlign::Start,
        ..ParagraphStyle::initial()
    };
    let content = ParagraphContent {
        text,
        map: &map,
        runs: &runs,
        boxes: &[],
        paragraph: &paragraph,
        scale: 1.0,
    };
    let mut shaper = shaper();
    let mut shaped = shaper.shape(&content);
    let broken = shaper.break_lines(
        &mut shaped,
        &BreakRequest::new(&content, Some(CssPx(600.0))),
    );
    LineMap::of(&shaper, &shaped, &broken)
}
