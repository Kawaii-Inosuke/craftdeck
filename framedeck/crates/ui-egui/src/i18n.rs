//! Interface text on dojo-i18n. The interface is English only: strings in code are English and are
//! shown as written, whatever the system's locale or a saved language preference says. The `tl!`
//! lookups stay, with no translation catalogs behind them.
//!
//! # Looking strings up
//! - `tl!` with a string literal: `I18N.t(lang(), ..)`, the UI string as shown. Use it for every
//!   label, button, heading, tooltip and hint.
//! - `I18N.t(lang(), name)` for a string that is not a literal (a name from a registry or a list),
//!   `I18N.tc(lang(), context, text)` when one English word needs a context.
//! - `dojo_video91::i18n::fmt` fills `{name}` placeholders.
//!
//! The interface language is one process-wide value ([`lang`]), always English, set through
//! [`apply_language`].

use std::sync::{Arc, LazyLock};

use dojo_video91::i18n::{Embedded, I18n, Lang};
use dojo_video91::ui::fonts::I18nScripts;

/// The languages the interface offers: English only. The saved code (`general.interfaceLanguage`,
/// `UiState::language`) and the name shown.
pub const LANGUAGES: &[(&str, &str)] = &[("en", "English")];

/// The catalogs of the offered languages other than English: none, the interface is English only.
pub static EMBEDDED: &Embedded = &[];

/// The app's translations, built on first use; a locale dojo-i18n cannot use is logged and its
/// strings show in English.
pub static I18N: LazyLock<Arc<I18n>> = LazyLock::new(|| {
    let offered: Vec<&str> = LANGUAGES.iter().map(|(code, _)| *code).filter(|code| *code != "en").collect();
    let (i18n, problems) = I18n::new(EMBEDDED, &offered);
    for problem in problems {
        log::warn!("translation catalogs: {problem}");
    }
    Arc::new(i18n)
});

thread_local! {
    /// The language the interface is drawn in, per thread: the interface is drawn on one thread, and a thread that
    /// switches language (a parallel test) does not change what another draws.
    static LANG: std::cell::Cell<Lang> = const { std::cell::Cell::new(Lang::EN) };
    /// Rises on each change of [`LANG`] on this thread, so what is built from translated text (the menu bar)
    /// rebuilds once per change instead of comparing the language each pass.
    static GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The language the interface is drawn in.
pub fn lang() -> Lang {
    LANG.with(std::cell::Cell::get)
}

/// Sets the language for drawing. Setting the language already shown changes nothing; a change
/// raises [`generation`]. The host in `ctx` follows the selected language.
pub fn set_lang(ctx: &egui::Context, lang: Lang) {
    if LANG.with(std::cell::Cell::get) != lang {
        LANG.with(|current| current.set(lang));
        GENERATION.with(|generation| generation.set(generation.get() + 1));
    }
    if let Some(host) = dojo_video91::host::Host::try_of_ctx(ctx)
        && host.lang() != lang
    {
        host.with_lang(lang).install(ctx);
    }
}

/// Runs `f` with this thread's interface language English, then puts the language back: for what is built in
/// English whatever the interface shows (the shipped menu). The live app's language and the host's are untouched.
pub fn in_english<R>(f: impl FnOnce() -> R) -> R {
    struct Restore(Lang);
    impl Drop for Restore {
        fn drop(&mut self) {
            LANG.with(|current| current.set(self.0));
        }
    }
    let _restore = Restore(LANG.with(|current| current.replace(Lang::EN)));
    f()
}

/// Translates an English UI string into the language shown (the `tl!` macro, for literals).
// Kept for readers not yet migrated: i18n::t; remove when they move to `I18N.t(lang(), ..)`
pub fn t(text: &str) -> &str {
    I18N.t(lang(), text)
}

/// Like [`t`], for an English string that needs a disambiguating `context`.
// Kept for the readers of i18n::tr_ctx; remove when they migrate to `I18N.tc(lang(), ..)`
pub fn tr_ctx<'a>(context: &str, text: &'a str) -> &'a str {
    I18N.tc(lang(), context, text)
}

/// Fills `{name}` placeholders; unknown ones stay as written.
// Kept for the readers of i18n::fmt; remove when they migrate to `dojo_video91::i18n::fmt`
pub fn fmt(template: &str, args: &[(&str, &str)]) -> String {
    dojo_video91::i18n::fmt(template, args)
}

/// Uppercases `text` for the language shown (Turkish-aware).
// Kept for the readers of i18n::to_uppercase; remove when they migrate to `Folder::to_upper`
pub fn to_uppercase(text: &str) -> String {
    dojo_video91::i18n::Folder::new(code(lang())).to_upper(text)
}

/// Lowercases `text` for the language shown (Turkish-aware).
// Kept for the readers of i18n::to_lowercase; remove when they migrate to the framework's folding
pub fn to_lowercase(text: &str) -> String {
    if dojo_video91::i18n::Folder::new(code(lang())).turkic() {
        let mapped: String = text
            .replace("I\u{0307}", "i")
            .chars()
            .map(|c| match c {
                'İ' => 'i',
                'I' => 'ı',
                other => other,
            })
            .collect();
        mapped.to_lowercase()
    } else {
        text.to_lowercase()
    }
}

/// Matches a search query against both the source and the displayed label.
// Kept for the readers of i18n::matches_query; remove when they migrate to `Folder::fold`
pub fn matches_query(text: &str, query: &str) -> bool {
    fn fold_query(s: &str) -> String {
        s.replace('İ', "i").replace('\u{0307}', "").to_lowercase()
    }
    fn fold_turkish(s: &str) -> String {
        let mapped: String = s
            .replace("I\u{0307}", "i")
            .chars()
            .map(|c| match c {
                'İ' => 'i',
                'I' => 'ı',
                other => other,
            })
            .collect();
        mapped.replace('\u{0307}', "").to_lowercase()
    }
    let q = fold_query(query);
    if fold_query(text).contains(&q) || fold_query(t(text)).contains(&q) {
        return true;
    }
    let q_tr = fold_turkish(query);
    fold_turkish(t(text)).contains(&q_tr) || fold_turkish(text).contains(&q_tr)
}

/// Rises with every change of the interface language: an input of what caches translated text.
pub fn generation() -> u64 {
    GENERATION.with(std::cell::Cell::get)
}

/// The drawing language of a saved code in [`LANGUAGES`], if it has translations or is English.
/// Codes outside the table and offered languages without a catalog have no drawing language.
pub fn code_lang(code: &str) -> Option<Lang> {
    if !LANGUAGES.iter().any(|(c, _)| *c == code) {
        return None;
    }
    I18N.from_code(code)
}

/// The saved code of `lang` (`pt-br`), as `UiState::language` and `general.interfaceLanguage`
/// hold it.
pub fn code(lang: Lang) -> &'static str {
    let code = I18N.code(lang);
    LANGUAGES.iter().map(|(c, _)| *c).find(|c| *c == code).unwrap_or("en")
}

/// The BCP 47 tag of `lang` as the accessibility protocol spells it (`pt-BR`, `zh-CN`): the saved
/// code with its region subtag in capitals.
pub fn bcp47(lang: Lang) -> String {
    code(lang)
        .split('-')
        .enumerate()
        .map(|(i, part)| if i > 0 && part.len() == 2 { part.to_ascii_uppercase() } else { part.to_owned() })
        .collect::<Vec<_>>()
        .join("-")
}

/// The language a saved preference names: always English, the only language the interface has,
/// whatever the preference or the system's locale says.
pub fn lang_for_pref(_value: &str, _system: &[String]) -> Lang {
    Lang::EN
}

/// The language the `system` preference shows: English (the interface has no other language).
pub fn system_lang(_hooks: &crate::HostHooks) -> Lang {
    Lang::EN
}

/// The language a saved preference `value` names: English, whatever it says.
pub fn pref_lang(_value: &str, _hooks: &crate::HostHooks) -> Lang {
    Lang::EN
}

/// Shows the interface in English, whatever the saved preference `code` says: it installs the
/// interface fonts and the language. Runs at launch and when the saved preference changes.
/// `app.ui.language` gets the code shown (`en`).
pub fn apply_language(app: &mut crate::VideoApp, ctx: &egui::Context, _code: &str) {
    // A web font still on its way is no longer wanted: the interface is English only.
    app.pending_web_font = None;
    app.hindi_pref_save_error = None;
    app.font_source.fonts(&I18nScripts, "en").install(ctx);
    app.ui.language = "en".to_owned();
    set_lang(ctx, Lang::EN);
    crate::dock::retitle(&mut app.workspaces);
    crate::graphics_notice::retranslate(app, ctx);
}

/// A web font the host is fetching for the saved language code `code`, identified by `id` so a
/// late answer to an earlier request is ignored.
#[derive(Clone, Debug)]
pub(crate) struct WebFontRequest {
    pub(crate) code: String,
    pub(crate) id: u64,
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::English;
