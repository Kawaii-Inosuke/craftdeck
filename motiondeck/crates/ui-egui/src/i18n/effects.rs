//! Effect names as the interface draws them, keyed by effect id (#821).
//!
//! The interface is English only, so an effect draws the registry's (`motionkit_effects`) English
//! name. Scripts, expressions, MCP and the control channel match on that name, and the property
//! tree stores it as the effect group's name. Legacy default names (aliases) draw the current
//! name; a name the user typed stays verbatim. Stored data is never changed.

/// The effect's name to draw: the registry's `english` name.
pub(crate) fn name(_id: &str, english: &str) -> String {
    english.to_string()
}

/// The name to draw for an effect group the property tree stores as `stored`: the current name,
/// plus the instance index the engine appends to a repeat (`Gaussian Blur 2`).
///
/// Current and legacy default names (including numeric instance suffixes) draw the current
/// name. Other names were supplied by the user and stay verbatim.
pub(crate) fn group(id: &str, stored: &str) -> String {
    let Some(spec) = motionkit_engine::effects::find(id) else { return stored.to_string() };
    let current = name(id, spec.name);
    for source in std::iter::once(spec.name).chain(motionkit_engine::effects::aliases(id).iter().copied()) {
        if stored == source {
            return current;
        }
        if let Some(index) = stored.strip_prefix(source).and_then(|rest| rest.strip_prefix(' '))
            && !index.is_empty()
            && index.bytes().all(|b| b.is_ascii_digit())
        {
            return format!("{current} {index}");
        }
    }
    stored.to_string()
}

/// The label to draw for the effect category `source` (the generated Effect menu's submenus and
/// Effects & Presets' folder rows).
pub(crate) fn category(source: &str) -> String {
    source.to_string()
}

/// Does effect `id` (registry name `english`) match the Effects & Presets search `query`
/// (lowercase)? Its current and legacy names both match.
pub(crate) fn matches(id: &str, english: &str, query: &str) -> bool {
    english.to_lowercase().contains(query) || motionkit_engine::effects::find(id).is_some_and(|spec| motionkit_engine::effects::name_matches(spec, query))
}

#[cfg(test)]
mod tests {
    use super::*;
    use motionkit_engine::effects;

    #[test]
    fn legacy_effect_names_draw_current_labels_without_changing_custom_names() {
        for spec in effects::registry() {
            let current = name(spec.id, spec.name);
            for alias in effects::aliases(spec.id) {
                assert_eq!(group(spec.id, alias), current, "{alias}");
                assert!(matches(spec.id, alias, &spec.name.to_lowercase()), "search current name of {alias}");
                assert!(matches(spec.id, spec.name, &alias.to_lowercase()), "search legacy name {alias}");
                assert_eq!(group(spec.id, &format!("{alias} 2")), format!("{current} 2"));
                let custom = format!("{alias} custom");
                assert_eq!(group(spec.id, &custom), custom);
            }
        }
    }

    /// A repeat keeps its instance index; a name the user typed stays verbatim.
    #[test]
    fn group_names_keep_the_instance_index_and_user_renames() {
        assert_eq!(group("ec.blur.gaussian", "Gaussian Blur"), "Gaussian Blur");
        assert_eq!(group("ec.blur.gaussian", "Gaussian Blur 2"), "Gaussian Blur 2");
        assert_eq!(group("ec.blur.gaussian", "Gaussian Blur 12"), "Gaussian Blur 12");
        assert_eq!(group("ec.blur.gaussian", "My Blur"), "My Blur");
        assert_eq!(group("ec.blur.gaussian", "Gaussian Blur X"), "Gaussian Blur X");
        assert_eq!(group("ec.blur.gaussian", "Gaussian Blur 2x"), "Gaussian Blur 2x");
        assert_eq!(name("ec.unknown.effect", "Mystery"), "Mystery");
        assert_eq!(category("Blur & Sharpen"), "Blur & Sharpen");
    }

    #[test]
    fn search_matches_the_registry_name() {
        assert!(matches("ec.blur.gaussian", "Gaussian Blur", "blur"));
        assert!(matches("ec.blur.gaussian", "Gaussian Blur", "gaussian"));
        assert!(!matches("ec.blur.gaussian", "Gaussian Blur", "sharpen"));
    }
}
