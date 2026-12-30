//! The integration binary of dojo-ui-shell: every test is a registered trial.

// The test files name the library as `dojo_ui`, as the crates that use it do.
extern crate dojo_ui_shell as dojo_ui;

pub(crate) mod body;
pub(crate) mod commands;
pub(crate) mod contract;
pub(crate) mod dialog;
pub(crate) mod measure;
pub(crate) mod notices;

pub(crate) mod shell;

dojo_ui::registry!();

fn main() {
    dojo_ui::testing::run(
        module_path!(),
        env!("CARGO_PKG_NAME"),
        &dojo_ui::testing::Registry::of(&[register, dojo_ui::testing::register, dojo_ui_test_kit::testing::register]),
    );
}
