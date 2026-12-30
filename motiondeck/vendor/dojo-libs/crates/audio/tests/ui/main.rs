//! The trials of the dojo-audio widgets: every test is a registered trial.

mod controls;
mod meter;
mod mixer;
mod response;

dojo_ui::registry!();

fn main() {
    dojo_ui::testing::run(
        module_path!(),
        env!("CARGO_PKG_NAME"),
        &dojo_ui::testing::Registry::of(&[register, dojo_audio::testing::register, dojo_ui::testing::register]),
    );
}
