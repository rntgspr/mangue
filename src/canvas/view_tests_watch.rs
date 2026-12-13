//! Headless tests of external file changes: clean documents reload, dirty
//! ones ask first, a vanished file is marked and saves warn on overwrite.

use super::*;

/// Opens a fresh copy of the sidebar fixture file in a new tab.
fn open_watched(
    tag: &str,
    cx: &mut TestAppContext,
) -> (Entity<Canvas>, &mut VisualTestContext, std::path::PathBuf) {
    let (view, cx) = open(cx);
    let file = sidebar_fixture(tag).join("a.bpmn");

    cx.update(|window, app| view.update(app, |c, cx| c.load(file.clone(), window, cx)));
    cx.run_until_parked();

    (view, cx, file)
}

/// Writes different bytes for the same diagram, as an external editor would.
fn touch_externally(file: &std::path::Path) {
    let xml = crate::io::export_xml(&crate::io::new_diagram());
    std::fs::write(file, format!("{xml}\n<!-- external -->\n")).unwrap();
}

/// Runs one disk check on the active document.
fn check(view: &Entity<Canvas>, cx: &mut VisualTestContext) {
    cx.update(|window, app| view.update(app, |c, cx| c.check_disk(window, cx)));
    cx.run_until_parked();
}

/// A clean document reloads silently and keeps its viewport.
#[gpui::test]
fn clean_document_reloads_without_prompt(cx: &mut TestAppContext) {
    let (view, cx, file) = open_watched("watch-clean", cx);
    let viewport = view.read_with(cx, |c, _| c.docs[c.active].viewport);

    touch_externally(&file);
    check(&view, cx);

    assert!(!cx.has_pending_prompt());
    assert_eq!(
        view.read_with(cx, |c, _| c.docs[c.active].disk),
        super::super::persist::fingerprint(&file)
    );
    assert_eq!(
        view.read_with(cx, |c, _| c.docs[c.active].viewport),
        viewport
    );
    assert!(!view.read_with(cx, |c, _| c.is_dirty()));
}

/// Unchanged files neither reload nor prompt.
#[gpui::test]
fn unchanged_file_is_ignored(cx: &mut TestAppContext) {
    let (view, cx, _file) = open_watched("watch-same", cx);

    view.update(cx, |c, _| c.docs[c.active].record_execute());
    check(&view, cx);

    assert!(!cx.has_pending_prompt());
    assert!(view.read_with(cx, |c, _| c.is_dirty()));
}

/// A dirty document asks; watching pauses until the answer, and Reload
/// resets the history.
#[gpui::test]
fn dirty_document_asks_and_reload_resets_history(cx: &mut TestAppContext) {
    let (view, cx, file) = open_watched("watch-reload", cx);

    view.update(cx, |c, _| c.docs[c.active].record_execute());
    touch_externally(&file);
    check(&view, cx);

    assert!(cx.has_pending_prompt());
    assert!(view.read_with(cx, |c, _| c.watch_paused));

    cx.simulate_prompt_answer("Reload");
    cx.run_until_parked();

    assert!(!view.read_with(cx, |c, _| c.watch_paused));
    assert!(!view.read_with(cx, |c, _| c.is_dirty()));
    assert_eq!(view.read_with(cx, |c, _| c.docs[c.active].history_len()), 0);
}

/// Keeping the changes leaves the document dirty and asks again only on a
/// later external change.
#[gpui::test]
fn keep_changes_asks_again_on_next_change(cx: &mut TestAppContext) {
    let (view, cx, file) = open_watched("watch-keep", cx);

    view.update(cx, |c, _| c.docs[c.active].record_execute());
    touch_externally(&file);
    check(&view, cx);
    cx.simulate_prompt_answer("Keep My Changes");
    cx.run_until_parked();

    assert!(view.read_with(cx, |c, _| c.is_dirty()));
    check(&view, cx);
    assert!(!cx.has_pending_prompt());

    std::fs::write(&file, crate::io::export_xml(&crate::io::new_diagram())).unwrap();
    check(&view, cx);
    assert!(cx.has_pending_prompt());
}

/// A deleted file marks the document in the window title.
#[gpui::test]
fn deleted_file_is_marked(cx: &mut TestAppContext) {
    let (view, cx, file) = open_watched("watch-deleted", cx);

    std::fs::remove_file(&file).unwrap();
    check(&view, cx);

    assert!(!cx.has_pending_prompt());
    assert!(view.read_with(cx, |c, _| c.title().contains("(deleted)")));
}

/// Saving over an externally changed file asks to overwrite; Cancel keeps
/// the external bytes.
#[gpui::test]
fn save_warns_before_overwriting_external_change(cx: &mut TestAppContext) {
    let (view, cx, file) = open_watched("watch-save", cx);

    view.update(cx, |c, _| c.docs[c.active].record_execute());
    touch_externally(&file);
    let external = std::fs::read_to_string(&file).unwrap();

    cx.update(|window, app| view.update(app, |c, cx| c.save(None, window, cx)));
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());

    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), external);
    assert!(view.read_with(cx, |c, _| c.is_dirty()));
}
