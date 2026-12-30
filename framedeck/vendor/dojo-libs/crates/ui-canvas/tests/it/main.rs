//! The integration binary of dojo-ui-canvas: every test is a registered trial.

// The test files name the library as `dojo_ui`, as the crates that use it do.
extern crate dojo_ui_canvas as dojo_ui;

pub(crate) mod canvas;
pub(crate) mod canvas_controls;
pub(crate) mod contract;
pub(crate) mod resized_raster;
// full-window parts
pub(crate) mod full_window_parts;
// end of full-window parts

mod detail_plan;

dojo_ui::registry!();

fn main() {
    dojo_ui::testing::run(
        module_path!(),
        env!("CARGO_PKG_NAME"),
        &dojo_ui::testing::Registry::of(&[register, dojo_ui::testing::register, dojo_ui_test_kit::testing::register]),
    );
}
