//! The DojoEffects91 App Suite as releases know it: each app's id, name and repository.
//!
//! An app that updates itself takes its own entry (`suite::PHOTODOJO`); the launcher takes all
//! of them. Installers use the list to tell a DojoEffects91 App's package from anyone else's.

use crate::app::App;

/// PhotoDojo, the image editor.
pub const PHOTODOJO: App = App::new("photodojo", "PhotoDojo", "Image editing", "dojo/photodojo");
/// VectorDojo, the vector illustration app.
pub const VECTORDOJO: App = App::new("vectordojo", "VectorDojo", "Vector illustration", "dojo/vectordojo");
/// Video, the video editor.
pub const VIDEOKIT: App = App::new("videokit", "Video", "Video editing, color and sound", "dojo/videokit");
/// LightDojo, the photo library and raw developer.
pub const LIGHTDOJO: App = App::new("lightdojo", "LightDojo", "Photo library and raw development", "dojo/lightdojo");
/// PdfDojo, the PDF reader and organizer (formerly PrintDojo).
pub const PDFDOJO: App = App {
    former_ids: &["printdojo"],
    former_names: &["PrintDojo"],
    ..App::new("pdfdojo", "PdfDojo", "Reading, organizing and protecting PDFs", "dojo/pdfdojo")
};
/// Motion, the motion graphics app.
pub const MOTIONKIT: App = App::new("motionkit", "Motion", "Motion graphics and visual effects", "dojo/motionkit");
/// DesignDojo, the page layout app.
pub const DESIGNDOJO: App = App::new("designdojo", "DesignDojo", "Page layout and publishing", "dojo/designdojo");
/// FigDojo, the interface design app.
pub const FIGDOJO: App = App::new("figdojo", "FigDojo", "Interface design and prototyping", "dojo/figdojo");
/// WordDojo, the writing and document design app.
pub const WORDDOJO: App = App::new("worddojo", "WordDojo", "Writing and document design", "dojo/worddojo");
/// SoundDojo, the audio app.
pub const SOUNDDOJO: App = App::new("sounddojo", "SoundDojo", "Recording, editing and mixing audio", "dojo/sounddojo");
/// DeckDojo, the presentation app.
pub const DECKDOJO: App = App::new("deckdojo", "DeckDojo", "Presentations and slide shows", "dojo/deckdojo");
/// CADDojo, the computer-aided design app.
pub const CADDOJO: App = App::new("caddojo", "CADDojo", "Computer-aided design and drafting", "dojo/caddojo");
/// GridDojo, the spreadsheet app.
pub const GRIDDOJO: App = App::new("griddojo", "GridDojo", "Spreadsheets and data", "dojo/griddojo");

/// Dojo Launcher, described like a DojoEffects91 App so it updates itself with the same machinery
/// (asset names `dojo-launcher-<ver>-…`, bundle id `com.dojo.dojo-launcher`,
/// `Dojo Launcher.app`). Not part of [`SUITE`].
pub const LAUNCHER: App = App::new("dojo-launcher", "Dojo Launcher", "Installs and updates the DojoEffects91 App Suite", "dojo/dojo-launcher");

/// The DojoEffects91 App Suite, in getdojo.com's display order.
pub const SUITE: [App; 13] = [
    PHOTODOJO,
    VECTORDOJO,
    VIDEOKIT,
    LIGHTDOJO,
    PDFDOJO,
    MOTIONKIT,
    DESIGNDOJO,
    FIGDOJO,
    WORDDOJO,
    SOUNDDOJO,
    DECKDOJO,
    CADDOJO,
    GRIDDOJO,
];

/// The suite's app with this id.
pub fn by_id(id: &str) -> Option<&'static App> {
    SUITE.iter().find(|a| a.id == id)
}
