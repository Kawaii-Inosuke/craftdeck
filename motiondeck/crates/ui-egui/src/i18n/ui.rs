//! Interface text *below* the menu bar: panel labels, buttons, field names, tooltips and the
//! sentences the panels draw themselves.
//!
//! The interface is English only: strings in code are English and are shown as written, whatever
//! the system's locale or a saved language preference says. The `tr` / `tr_args` lookups stay, with
//! no translation catalogs behind them.

use std::cell::Cell;
use std::fmt::Display;

thread_local! {
    /// The interface language: always "en".
    static CURRENT: Cell<&'static str> = const { Cell::new("en") };
}

/// Remember the language the panels draw in: called from the frame loop with the language the
/// fonts were installed for (always English).
pub(crate) fn set_current(language: &'static str) {
    CURRENT.with(|c| c.set(language));
}

/// The language [`tr`] and [`tr_args`] are using.
pub(crate) fn current() -> &'static str {
    CURRENT.with(Cell::get)
}

/// One interface string as shown: `text` itself (English only).
pub fn tr(text: &str) -> &str {
    text
}

/// An interface string that carries values: each `{}` takes the next argument. A missing argument
/// leaves its placeholder out and extra ones are ignored, so this cannot panic.
pub fn tr_args(text: &str, args: &[&dyn Display]) -> String {
    let template = tr(text);
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    let mut n = 0;
    while let Some(at) = rest.find("{}") {
        out.push_str(&rest[..at]);
        if let Some(arg) = args.get(n) {
            out.push_str(&arg.to_string());
        }
        n += 1;
        rest = &rest[at + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Text passes through unchanged: a filename or layer name must never be rewritten.
    #[test]
    fn english_and_unknown_text_pass_through() {
        assert_eq!(tr("Composition Name:"), "Composition Name:");
        assert_eq!(tr("my layer.mp4"), "my layer.mp4");
    }

    /// Values fill the placeholders in order, and a missing value is dropped instead of panicking.
    #[test]
    fn tr_args_fills_values_in_order() {
        assert_eq!(tr_args("Step {} of {}: {}", &[&1, &3, &"Colour"]), "Step 1 of 3: Colour");
        assert_eq!(tr_args("Proxy Use: {}", &[&"Best"]), "Proxy Use: Best");
        assert_eq!(tr_args("Proxy Use: {}", &[]), "Proxy Use: ");
    }
}
