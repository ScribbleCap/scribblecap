# Decision lifecycle notes

Accepted decision files are immutable under the repository's AGENTS.md rule. A
replacement decision records the changed policy; a historical "Accepted" status
does not mean that policy is still current after it has been superseded.

| Historical decision | Current replacement |
|---|---|
| [0015 — Destructive raster privacy commits](0015-destructive-raster-privacy.md) | **Superseded by [0017 — Background privacy edits with session undo](0017-background-privacy-session-undo.md).** Privacy changes only the background and preserves annotations and session undo. |

## Proposed partial supersession

[0020 — Canvas transforms with editable annotations](0020-canvas-transform-annotations.md)
is **Proposed**. If accepted and implemented, it supersedes only 0017's rule that
raster canvas transforms clear snapshots: transforms will participate in the same
session history as privacy edits. Background-only privacy behavior, current-resource-only
saves, history budgets, fresh history on New/Open/Paste and save-target clearing
remain in force. No part of 0017 is superseded yet; its Accepted file is unchanged.

Decision 0016 ([in-app capture](0016-in-app-capture.md)) records the M4-5 work.
