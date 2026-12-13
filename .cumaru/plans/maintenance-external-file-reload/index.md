---
human_revised: false
scope:
  - modeler/io
  - modeler/canvas
  - modeler/code-editor
status: in-progress
summary: Watch the active document's file on disk and reload the rendered BPMN, asking first when there are unsaved changes.
targets: [platform]
aux: []
---

# External file reload

## Overview

mangue must follow edits made to the open `.bpmn` file by other tools. A timer
polls the active tab's file once per second and compares a fingerprint of its
bytes with the one recorded at the last load, save or acknowledged change. Own
saves never trigger a reload.

## Acceptance Criteria (EARS / RFC 2119)

- WHEN the active document's file changes on disk AND the document has no unsaved changes THE SYSTEM SHALL reload it, keeping viewport and plane, clearing selection and resetting undo/redo.
- WHEN the active document's file changes on disk AND the document is dirty or has unsynced code-editor text THE SYSTEM SHALL ask whether to reload.
- WHILE that prompt is open THE SYSTEM SHALL stop checking the file, and SHALL resume after the answer.
- WHEN the user keeps the changes THE SYSTEM SHALL ask again only on a later external change.
- WHEN saving over a file changed on disk since the last load or save THE SYSTEM SHALL ask to overwrite first.
- WHEN the reloaded XML fails to import THE SYSTEM SHALL alert as a failed open and keep the current model.
- WHEN the bound file disappears THE SYSTEM SHALL mark the document as deleted in the window title.
- Only the active tab MUST be watched; a tab resumes being watched when activated.

## Plan / DAG

| Task | Title | Status | Depends on |
|------|-------|--------|-----------|
| [T1](t1.md) | Disk fingerprint and document reload state | done | — |
| [T2](t2.md) | Polling, prompts and save overwrite guard | done | T1 |
| [T3](t3.md) | Headless tests | blocked | T2 |

## Out of scope

- Watching background tabs.
- OS file-event APIs (`notify` crate); polling was chosen for simplicity.
- Marking a deleted file in the tab label.

## Risks

- The overwrite prompt saves the active tab after the answer; switching tabs while it is open could target another document.
- Tests need the Metal Toolchain (`gpui` `test-support`), currently missing on this machine.
