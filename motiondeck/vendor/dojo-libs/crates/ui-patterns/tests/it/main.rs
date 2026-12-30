//! The integration binary of dojo-ui-patterns: every test is a registered trial.

// The test files name the library as `dojo_ui`, as the crates that use it do.
extern crate dojo_ui_patterns as dojo_ui;

pub(crate) mod blend_keys;
pub(crate) mod docking;
pub(crate) mod form_dialogs;
pub(crate) mod language_packs;

// Panels family.
pub(crate) mod panels;

pub(crate) mod preferences;
pub(crate) mod presets;

dojo_ui::registry!();

fn main() {
    dojo_ui::testing::run(
        module_path!(),
        env!("CARGO_PKG_NAME"),
        &dojo_ui::testing::Registry::of(&[register, dojo_ui::testing::register, dojo_ui_test_kit::testing::register]),
    );
}
