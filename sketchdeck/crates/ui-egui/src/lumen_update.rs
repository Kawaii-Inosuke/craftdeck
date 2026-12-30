//! SketchDeck's version, and its updates: CraftDeck installs every update of SketchDeck, FrameDeck
//! and MotionDeck (one installer for all four apps), so SketchDeck never checks or downloads one
//! itself and contacts no release server (asked to check, it says so: [`crate::updates_ui`]).

/// This build's version, from the tag it was built from (`LUMEN_RELEASE`, set by the build
/// workflow); `None` for a build made without one.
pub fn version() -> Option<&'static str> {
    option_env!("LUMEN_RELEASE").filter(|v| !v.trim().is_empty())
}
