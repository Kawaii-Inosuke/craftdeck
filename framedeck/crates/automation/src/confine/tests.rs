use super::*;
use serde_json::json;

/// `in` (read), `out` (write) and `elsewhere` (neither) in a fresh folder, with a file in each.
struct Folders {
    _tmp: tempfile::TempDir,
    read: PathBuf,
    write: PathBuf,
    outside: PathBuf,
}

fn folders() -> Folders {
    let tmp = tempfile::tempdir().unwrap();
    let (read, write, outside) = (tmp.path().join("in"), tmp.path().join("out"), tmp.path().join("elsewhere"));
    for d in [&read, &write, &outside] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(read.join("own.png"), b"own").unwrap();
    std::fs::write(outside.join("secret.png"), b"secret").unwrap();
    Folders { _tmp: tmp, read, write, outside }
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn confined(f: &Folders) -> Confinement {
    Confinement::new(std::slice::from_ref(&f.read), std::slice::from_ref(&f.write))
}

fn refused(r: Result<impl std::fmt::Debug>) -> String {
    match r {
        Ok(v) => panic!("allowed: {v:?}"),
        Err(e) => e.to_string(),
    }
}

/// A link at `link` to the folder `target`: a symbolic link on Unix, a junction on Windows (which
/// needs no special rights).
fn link_folder(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        let ok = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(link).arg(target).output().unwrap();
        assert!(ok.status.success(), "mklink /J: {}", String::from_utf8_lossy(&ok.stderr));
    }
}

#[test]
fn files_inside_the_folders_pass_and_others_are_refused() {
    let f = folders();
    let c = confined(&f);
    assert!(c.check(&s(&f.read.join("own.png")), Access::Read).is_ok());
    assert!(c.check(&s(&f.write.join("new").join("cut.mp4")), Access::Write).is_ok(), "a file that doesn't exist yet in a write folder");
    assert!(c.check(&s(&f.write.join("cut.mp4")), Access::Read).is_ok(), "a write folder may be read");
    let e = refused(c.check(&s(&f.read.join("cut.mp4")), Access::Write));
    assert!(e.contains("outside the folders"), "{e}");
    let e = refused(c.check(&s(&f.outside.join("secret.png")), Access::Read));
    assert!(e.contains("outside the folders") && e.contains("agent_folders"), "{e}");
    // A folder whose name starts like a granted one is another folder.
    let twin = f.read.with_file_name("in-twin");
    std::fs::create_dir_all(&twin).unwrap();
    refused(c.check(&s(&twin.join("a.png")), Access::Read));
}

#[test]
fn relative_paths_and_dot_dot_are_refused() {
    let f = folders();
    let c = confined(&f);
    let e = refused(c.check("../elsewhere/secret.png", Access::Read));
    assert!(e.contains("full path"), "{e}");
    refused(c.check("own.png", Access::Read));
    // Climbing out of a granted folder, though the path starts inside it.
    let climb = format!("{}{}..{}elsewhere{}secret.png", s(&f.read), std::path::MAIN_SEPARATOR, std::path::MAIN_SEPARATOR, std::path::MAIN_SEPARATOR);
    let e = refused(c.check(&climb, Access::Read));
    assert!(e.contains("`..`"), "{e}");
    // The same through a command, relative and climbing.
    let e = refused(c.check_command("file.import", &json!({"paths": ["../elsewhere/secret.png"]})));
    assert!(e.contains("full path"), "{e}");
    refused(c.check_command("file.import", &json!({"paths": [climb]})));
}

#[test]
fn a_link_out_of_a_granted_folder_is_followed_and_refused() {
    let f = folders();
    link_folder(&f.outside, &f.read.join("linked"));
    let c = confined(&f);
    let through = f.read.join("linked").join("secret.png");
    assert!(std::fs::read(&through).is_ok(), "the link leads to the outside file");
    let e = refused(c.check(&s(&through), Access::Read));
    assert!(e.contains("outside the folders"), "{e}");
    // Saving through it is refused too, also for a file that doesn't exist yet.
    refused(c.check(&s(&f.read.join("linked").join("new.mp4")), Access::Write));
    // Importing the folder that holds the link.
    let e = refused(c.check_command("file.import", &json!({"paths": [s(&f.read)]})));
    assert!(e.contains("link"), "{e}");
}

#[cfg(windows)]
#[test]
fn network_paths_outside_the_folders_are_refused() {
    let f = folders();
    let c = confined(&f);
    refused(c.check(r"\\localhost\C$\Windows\win.ini", Access::Read));
    refused(c.check(r"\\?\UNC\localhost\C$\Windows\win.ini", Access::Read));
}

#[test]
fn commands_are_checked_by_their_file_parameters_and_every_other_full_path() {
    let f = folders();
    let c = confined(&f);
    let own = s(&f.read.join("own.png"));
    let secret = s(&f.outside.join("secret.png"));
    assert_eq!(c.check_command("file.import", &json!({"paths": [own]})).unwrap(), vec![]);
    refused(c.check_command("file.import", &json!({"paths": [own, secret]})));
    refused(c.check_command("media.relink", &json!({"item": 1, "path": secret})));
    // Saving and exporting need a write folder.
    refused(c.check_command("file.saveAs", &json!({"path": s(&f.read.join("p.fcproj"))})));
    assert!(c.check_command("file.saveAs", &json!({"path": s(&f.write.join("p.fcproj"))})).is_ok());
    refused(c.check_command("file.exportMedia", &json!({"path": s(&f.outside.join("cut.mp4"))})));
    // A path anywhere else in the parameters.
    refused(c.check_command("file.exportMedia", &json!({"path": s(&f.write.join("cut.mp4")), "settings": {"sidecar": secret}})));
    refused(c.check_command("prefs.set", &json!({"key": "export.defaultFolder", "value": s(&f.outside)})));
    // Words that aren't paths still pass.
    assert!(c.check_command("effects.list", &json!({"folder": "Blur & Sharpen"})).is_ok());
    assert!(c.check_command("state.inspect", &json!({"folder": "Video Transitions/Wipe"})).is_ok());
    assert!(c.check_command("captions.setText", &json!({"text": "see ../notes"})).is_ok());
    assert!(c.check_command("sequence.inspect", &json!({"from": "00:00:01:00"})).is_ok());
    // A destination it would choose itself must be given.
    let e = refused(c.check_command("export.quick", &json!({})));
    assert!(e.contains("give `path`"), "{e}");
    refused(c.check_command("clip.extractAudio", &json!({"items": [1]})));
    assert!(c.check_command("clip.extractAudio", &json!({"items": [1], "dir": s(&f.write)})).is_ok());
    // Handing a file to another program, recording the microphone.
    refused(c.check_command("file.reveal", &json!({})));
    refused(c.check_command("audio.voiceover.start", &json!({})));
}

#[test]
fn nothing_granted_allows_nothing() {
    let f = folders();
    let none = Confinement::new(&[], &[]);
    let e = refused(none.check(&s(&f.read.join("own.png")), Access::Read));
    assert!(e.contains("no folder is set"), "{e}");
    // A folder that doesn't exist grants nothing.
    let gone = Confinement::new(&[f.read.join("missing")], &[]);
    refused(gone.check(&s(&f.read.join("own.png")), Access::Read));
}

#[test]
fn the_open_projects_folder_counts_as_an_agent_folder() {
    let f = folders();
    let c = confined(&f);
    let project_dir = f.outside.clone();
    refused(c.check(&s(&project_dir.join("render.mp4")), Access::Write));
    let with = c.with_folder(&project_dir);
    assert!(with.check(&s(&project_dir.join("render.mp4")), Access::Write).is_ok());
    assert!(with.check(&s(&project_dir.join("secret.png")), Access::Read).is_ok());
}

#[test]
fn a_project_may_only_name_media_inside_the_folders() {
    let f = folders();
    let c = confined(&f);
    let project = |name: &str, media: &str| {
        let path = f.read.join(name);
        std::fs::write(&path, json!({"items": [{"media": {"File": {"path": media}}}]}).to_string()).unwrap();
        path
    };
    let own = project("own.fcproj", "own.png");
    assert!(c.check_command("file.open", &json!({"path": s(&own)})).is_ok());
    // Relative to the project, climbing out of the folder: the file is really there.
    let relative = project("relative.fcproj", "../elsewhere/secret.png");
    assert!(f.read.join("..").join("elsewhere").join("secret.png").exists());
    let e = refused(c.check_command("file.open", &json!({"path": s(&relative)})));
    assert!(e.contains("../elsewhere/secret.png"), "{e}");
    let absolute = project("absolute.fcproj", &s(&f.outside.join("secret.png")));
    refused(c.check_command("file.open", &json!({"path": s(&absolute)})));
    refused(c.check_command("file.import", &json!({"paths": [s(&absolute)]})));
    // A new `.framedeck` project is checked the same way as an older `.fcproj`.
    let own_new = project("own.framedeck", "own.png");
    assert!(c.check_command("file.open", &json!({"path": s(&own_new)})).is_ok());
    let absolute_new = project("absolute.FrameDeck", &s(&f.outside.join("secret.png")));
    refused(c.check_command("file.open", &json!({"path": s(&absolute_new)})));
    refused(c.check_command("file.import", &json!({"paths": [s(&absolute_new)]})));
    // Timelines from other editors aren't opened for agents.
    std::fs::write(f.read.join("cut.edl"), "TITLE: cut\n").unwrap();
    let e = refused(c.check_command("file.import", &json!({"paths": [s(&f.read.join("cut.edl"))]})));
    assert!(e.contains("other editors"), "{e}");
}

#[test]
fn starting_the_export_queue_checks_every_output() {
    let f = folders();
    let c = confined(&f);
    assert_eq!(c.check_command("export.queue.start", &json!({})).unwrap(), vec![Lookup::QueueOutputs]);
    let inside = json!([{"id": 1, "path": s(&f.write.join("a.mp4")), "status": "ready"}]);
    assert!(c.check_lookup(&Lookup::QueueOutputs, &inside).is_ok());
    let outside = json!([{"id": 1, "path": s(&f.write.join("a.mp4"))}, {"id": 2, "path": s(&f.outside.join("b.mp4"))}]);
    refused(c.check_lookup(&Lookup::QueueOutputs, &outside));
}
