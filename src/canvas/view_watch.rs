//! External file changes of the active `Canvas` document: a polling timer
//! compares the bound file with its last known fingerprint, reloads a clean
//! document and asks before replacing unsaved changes.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{Context, PromptLevel, Window};

use super::{AfterConfirm, Canvas};

/// Delay between two checks of the active document's file.
const POLL: Duration = Duration::from_secs(1);

/// Buttons of the external-change prompt, in answer order.
const RELOAD_ANSWERS: [&str; 2] = ["Reload", "Keep My Changes"];

/// Buttons of the overwrite-on-save prompt, in answer order.
const OVERWRITE_ANSWERS: [&str; 2] = ["Overwrite", "Cancel"];

impl Canvas {
    /// Starts the timer that checks the active document's file once per
    /// `POLL` for as long as the canvas lives.
    pub(super) fn watch_files(window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;

                let alive = this.update_in(cx, |canvas, window, cx| canvas.check_disk(window, cx));
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Compares the active document's file with its fingerprint: marks a
    /// vanished file, reloads a changed file when nothing is unsaved, and
    /// otherwise asks whether to reload. Skipped while a prompt is open.
    pub(super) fn check_disk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.watch_paused {
            return;
        }

        let Some(doc) = self.docs.get_mut(self.active) else {
            return;
        };
        let Some(path) = doc.path.clone() else {
            return;
        };

        if !path.exists() {
            if !doc.missing {
                doc.missing = true;
                cx.notify();
            }
            return;
        }

        let current = super::super::persist::fingerprint(&path);
        if current.is_none() || current == doc.disk {
            return;
        }

        if self.has_unsaved(cx) {
            self.ask_reload(path, current, window, cx);
        } else {
            self.reload_from_disk(&path, current, window, cx);
        }
    }

    /// Whether the active document has unsaved work: a dirty history or code
    /// editor text that differs from the model.
    pub(super) fn has_unsaved(&self, cx: &Context<Self>) -> bool {
        let Some(doc) = self.docs.get(self.active) else {
            return false;
        };
        if doc.is_dirty() {
            return true;
        }

        doc.editor.as_ref().is_some_and(|editor| {
            editor.read(cx).value().to_string() != crate::io::export_xml(&doc.definitions)
        })
    }

    /// Asks whether to reload `path` over unsaved changes; watching pauses
    /// until the answer. Keeping the changes acknowledges `current`, so only
    /// a later external change asks again.
    fn ask_reload(
        &mut self,
        path: PathBuf,
        current: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.watch_paused = true;

        let index = self.active;
        let message = format!(
            "{} changed on disk. Do you want to reload it?",
            self.docs[index].title_name()
        );
        let answer = window.prompt(
            PromptLevel::Warning,
            &message,
            Some("Reloading discards your unsaved changes."),
            &RELOAD_ANSWERS,
            cx,
        );

        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;

            let _ = this.update_in(cx, |this, window, cx| {
                this.watch_paused = false;

                let same = this.docs.get(index).and_then(|d| d.path.as_ref()) == Some(&path);
                if !same {
                    return;
                }

                match answer {
                    Ok(0) if this.active == index => {
                        this.reload_from_disk(&path, current, window, cx)
                    }
                    _ => this.docs[index].disk = current,
                }
            });
        })
        .detach();
    }

    /// Reloads the active document from `path`, keeping its viewport and
    /// plane; a file that fails to import is reported like a failed open and
    /// leaves the document as it was.
    fn reload_from_disk(
        &mut self,
        path: &std::path::Path,
        current: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match super::super::persist::open(path) {
            Ok(definitions) => {
                self.reset_transient(cx);
                self.docs[self.active].reload_model(definitions, current);
                cx.notify();
            }
            Err(err) => {
                self.docs[self.active].disk = current;
                self.alert_open_failure(path, &err, window, cx);
            }
        }
    }

    /// Runs `save` right away unless the file changed on disk since it was
    /// last loaded or saved; then asks to overwrite it first.
    pub(super) fn confirm_overwrite(
        &mut self,
        path: PathBuf,
        then: Option<AfterConfirm>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Option<AfterConfirm>> {
        let doc = &self.docs[self.active];
        let current = super::super::persist::fingerprint(&path);
        if current.is_none() || current == doc.disk {
            return Some(then);
        }

        self.watch_paused = true;

        let message = format!(
            "{} changed on disk. Do you want to overwrite it?",
            doc.title_name()
        );
        let answer = window.prompt(
            PromptLevel::Warning,
            &message,
            Some("Saving replaces the version on disk."),
            &OVERWRITE_ANSWERS,
            cx,
        );

        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;

            let _ = this.update_in(cx, |this, window, cx| {
                this.watch_paused = false;
                if !matches!(answer, Ok(0)) {
                    return;
                }

                this.docs[this.active].disk = current;
                this.save(then, window, cx);
            });
        })
        .detach();

        None
    }
}
