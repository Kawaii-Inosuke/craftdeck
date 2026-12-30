//! A dock that shows its panel tabs as blocks (`PanelTabLook::Block`) lays its tab strip on `surface.canvas` and
//! fills the shown tab with `surface.control`. In the themes a block-tab dock is shown under, the two must differ
//! enough for the shown tab to stand out from its strip (vectordojo#11838: the light Modern variant set them 0.012
//! OKLCH lightness apart).

use dojo_theme::{AppId, Appearance, Contrast, Mode, Size, TextSize, builtins, resolve};

/// Least OKLCH lightness difference between the shown block tab's fill and its strip. The light Pro theme, the
/// closest pair in these themes that passes, sets them about 0.037 apart.
const BLOCK_TAB_MIN: f64 = 0.035;

/// The built-in themes VectorDojo's Color Scheme and Brightness settings select, each with the modes it is shown
/// in there. Each is checked at standard and high contrast.
const BLOCK_TAB_THEMES: [(&str, &[Mode]); 5] = [
    ("dojo_effects91.pro", &[Mode::Light, Mode::Dark]),
    ("dojo_effects91.pro-light-gray", &[Mode::Light]),
    ("dojo_effects91.dojo", &[Mode::Dark]),
    ("dojo_effects91.vectordojo-modern", &[Mode::Light, Mode::Dark]),
    ("dojo_effects91.vectordojo-modern-medium", &[Mode::Light, Mode::Dark]),
];

#[test]
fn the_shown_block_tab_stands_apart_from_its_strip() {
    let app = AppId::parse("vectordojo").unwrap();
    let mut close = Vec::new();
    for (id, modes) in BLOCK_TAB_THEMES {
        let theme = builtins().iter().find(|theme| theme.id.as_str() == id).unwrap_or_else(|| panic!("{id} is a built-in theme"));
        for &mode in modes {
            for contrast in [Contrast::Standard, Contrast::High] {
                let appearance = Appearance { mode, contrast, size: Size::Comfortable, text_size: TextSize::Small, reduced_motion: false };
                let c = resolve(theme, appearance, Some(&app)).tokens.color;
                let apart = (c.surface.control.to_oklch().l - c.surface.canvas.to_oklch().l).abs();
                if apart < BLOCK_TAB_MIN {
                    close.push(format!("{id} {mode:?} {contrast:?}: {apart:.4}"));
                }
            }
        }
    }
    assert!(close.is_empty(), "surface.control within {BLOCK_TAB_MIN} OKLCH lightness of surface.canvas: {close:?}");
}
