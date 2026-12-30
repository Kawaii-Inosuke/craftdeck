//! The integration binary of dojo-table: every test is a registered trial.

pub(crate) mod conditions;
pub(crate) mod grid;
pub(crate) mod outline;
pub(crate) mod refpick;
pub(crate) mod slicer;

dojo_ui::registry!();

fn main() {
    dojo_ui::testing::run(module_path!(), env!("CARGO_PKG_NAME"), &dojo_ui::testing::Registry::of(&[register, dojo_table::ui::testing::register]));
}
