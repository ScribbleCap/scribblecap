<!--
PR title: same rules as a commit subject — imperative, capitalised, <= 72
chars, no trailing period, roadmap task id or issue in parentheses, e.g.
"Add Windows Graphics Capture backend (M4-2)".
Every section below is required. Write "None" or "N/A — <reason>" instead of
deleting a section. PRs with empty sections or unticked boxes are not reviewed.
See docs/contributing/pull-requests.md.
-->

## Task

<!-- Roadmap task id and title, or issue link. Use "Closes #..." only when this
     PR fully resolves the issue. -->

Roadmap: <!-- e.g. M4-2 Windows capture backend, or None -->
Issue: <!-- Closes #123 / Refs #123 / None -->

## Problem

<!-- What was wrong or missing, in one or two sentences. -->

## Change

<!-- What this PR does and the resulting behaviour. Bullet the notable points;
     do not paste a file list. -->

## Acceptance criteria

<!-- Copy each acceptance criterion from the roadmap task and tick it. -->

- [ ]

## Validation

<!-- Commands run and results. Name the OSes you tested on locally.
     Explain any check you did not run. -->

| Check | Result |
|---|---|
| `pnpm --dir ui lint` / `test` / `build` | |
| `cargo fmt --all -- --check` | |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | |
| `cargo test --workspace --locked` | |
| Manual testing (OS + steps) | |

<!-- UI changes: before/after screenshots. Rendering changes: golden diff
     reviewed. -->

## Compatibility

<!-- Saved-file / format compatibility, export-and-reopen behaviour, redaction
     effects, and how each was validated. "None" if not affected. -->

## Dependencies

<!-- New or upgraded dependencies with licence (must be compatible with
     MIT OR Apache-2.0). "None" if unchanged. -->

## Decisions and docs

<!-- New decision record (docs/decisions/NNNN-*.md) and docs updated, or
     "None". Note any deferred roadmap update. -->

## Checklist

- [ ] Title follows the commit subject rules and names the task id or issue.
- [ ] Scoped to one task; no drive-by refactors.
- [ ] Every acceptance criterion above is met.
- [ ] Tests added or updated (regression test for every fix).
- [ ] Docs updated; roadmap task marked done if complete.
- [ ] Commits follow [the commit rules](https://github.com/ScribbleCap/scribblecap/blob/main/docs/contributing/commits.md).
- [ ] `crates/core` stays free of UI and OS APIs.
- [ ] Clean room: original or appropriately licensed; no Skitch/Evernote code,
      decompiled output, assets or branding, and no constants, formulas or
      formats taken from them; nothing from `re-work/` or `notes/`.
- [ ] No secrets, personal images or private logs committed.
