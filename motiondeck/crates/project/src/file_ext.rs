//! Project file extensions, old and new.
//!
//! New projects are saved as `.motiondeck` ([`PROJECT_EXT`]) and their XML copy as plain `.xml`
//! ([`XML_PROJECT_EXT`]). Files from before keep working: `.ecproj` ([`LEGACY_PROJECT_EXTS`])
//! and `.ecprojx` ([`LEGACY_XML_PROJECT_EXTS`]) still open, and an opened old file is saved back
//! under its own name and extension. Every check here ignores case.

use std::path::Path;

/// The extension new projects are saved with.
pub const PROJECT_EXT: &str = "motiondeck";
/// Project extensions of earlier versions, still opened and saved in place.
pub const LEGACY_PROJECT_EXTS: &[&str] = &["ecproj"];
/// Every project (JSON) extension: the new one first.
pub const PROJECT_EXTS: &[&str] = &["motiondeck", "ecproj"];
/// The extension a new XML copy (File ▸ Save a Copy As XML…) gets.
pub const XML_PROJECT_EXT: &str = "xml";
/// XML copy extensions of earlier versions, still opened and saved in place.
pub const LEGACY_XML_PROJECT_EXTS: &[&str] = &["ecprojx"];
/// The extensions a "MotionDeck Project" open filter, drop or command line takes as a project:
/// the project extensions and the old XML copy's. Plain `.xml` is left out: it is also Final Cut
/// Pro / Premiere XML (File ▸ Import ▸ Timeline), so only an explicit Open of a project reads it,
/// and the file's content (a `<MotionProject>` root) tells it apart.
pub const OPEN_PROJECT_EXTS: &[&str] = &["motiondeck", "ecproj", "ecprojx"];

fn ext_of(path: &str) -> Option<&str> {
    Path::new(path).extension()?.to_str()
}

fn any(list: &[&str], ext: &str) -> bool {
    list.iter().any(|x| x.eq_ignore_ascii_case(ext))
}

/// Whether `ext` (without the dot) is a project's: `motiondeck` or the old `ecproj`.
pub fn is_project_ext(ext: &str) -> bool {
    any(PROJECT_EXTS, ext)
}

/// Whether `path` names a project file (`.motiondeck` or `.ecproj`).
pub fn is_project_path(path: &str) -> bool {
    ext_of(path).is_some_and(is_project_ext)
}

/// [`is_project_path`] for a [`Path`].
pub fn is_project_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(is_project_ext)
}

/// Whether `ext` names a project in any form a project open takes by extension alone:
/// `.motiondeck`, `.ecproj` or the old XML copy `.ecprojx` ([`OPEN_PROJECT_EXTS`]).
pub fn is_openable_project_ext(ext: &str) -> bool {
    any(OPEN_PROJECT_EXTS, ext)
}

/// [`is_openable_project_ext`] for a path.
pub fn is_openable_project_path(path: &str) -> bool {
    ext_of(path).is_some_and(is_openable_project_ext)
}

/// Whether `ext` is an XML copy's: the old `ecprojx` or `xml`.
pub fn is_xml_project_ext(ext: &str) -> bool {
    ext.eq_ignore_ascii_case(XML_PROJECT_EXT) || any(LEGACY_XML_PROJECT_EXTS, ext)
}

/// Whether `path` is written as an XML copy (`.ecprojx` or `.xml`).
pub fn is_xml_project_path(path: &str) -> bool {
    ext_of(path).is_some_and(is_xml_project_ext)
}

/// `name` as a new project's file name: `name.motiondeck`.
pub fn project_file_name(name: &str) -> String {
    format!("{name}.{PROJECT_EXT}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_and_old_extensions_are_projects() {
        for p in ["/a/Intro.motiondeck", "/a/Intro.MotionDeck", "/a/Intro.ecproj", "C:\\x\\Old.ECPROJ"] {
            assert!(is_project_path(p), "{p}");
            assert!(is_project_file(Path::new(p)), "{p}");
            assert!(is_openable_project_path(p), "{p}");
        }
        for p in ["/a/Intro.ecprojx", "/a/Intro.xml", "/a/clip.mov", "/a/motiondeck", "/a/Intro"] {
            assert!(!is_project_path(p), "{p}");
        }
        assert!(is_openable_project_path("/a/Old.ecprojx"));
        assert!(!is_openable_project_path("/a/timeline.xml"), "plain .xml is also FCP/Premiere XML");
    }

    #[test]
    fn xml_copies_old_and_new() {
        assert!(is_xml_project_path("/a/Intro.xml") && is_xml_project_path("/a/Intro.ecprojx") && is_xml_project_path("/a/I.XML"));
        assert!(!is_xml_project_path("/a/Intro.motiondeck") && !is_xml_project_path("/a/Intro.ecproj"));
    }

    #[test]
    fn new_project_names_use_the_new_extension() {
        assert_eq!(project_file_name("Untitled Project"), "Untitled Project.motiondeck");
        assert_eq!(PROJECT_EXTS[0], PROJECT_EXT);
        assert!(LEGACY_PROJECT_EXTS.iter().all(|e| is_project_ext(e)));
    }
}
