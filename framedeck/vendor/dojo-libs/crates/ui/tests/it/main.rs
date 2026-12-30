//! The integration binary of dojo-ui: every test is a registered trial.

pub(crate) mod api_map;
pub(crate) mod canvas;
pub(crate) mod components_index;
pub(crate) mod form_dialogs;

pub(crate) mod shell;

dojo_ui::registry!();

fn main() {
    dojo_ui::testing::run(
        module_path!(),
        env!("CARGO_PKG_NAME"),
        &dojo_ui::testing::Registry::of(&[register, dojo_ui::testing::register_library]),
    );
}
