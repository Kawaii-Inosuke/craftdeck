//! The integration binary of dojo-ui-panels: every test is a registered trial.

// The test files name the library as `dojo_ui`, as the crates that use it do.
extern crate dojo_ui_panels as dojo_ui;

pub(crate) mod access;
pub(crate) mod arrange;
pub(crate) mod arrange_tile;
pub(crate) mod body;
pub(crate) mod dialog_lines;
pub(crate) mod dialogs;
pub(crate) mod dock_group;
pub(crate) mod docking;
// outer edit
pub(crate) mod edit;
// end of outer edit
pub(crate) mod focus;
pub(crate) mod internals;
pub(crate) mod list;
pub(crate) mod popup_surface;
pub(crate) mod prompts_keys;

pub(crate) mod rails;
pub(crate) mod sections;
pub(crate) mod story_shapes;

dojo_ui::registry!();

fn main() {
    dojo_ui::testing::run(module_path!(), env!("CARGO_PKG_NAME"), &dojo_ui::testing::Registry::of(&[register, dojo_ui::testing::register]));
}
