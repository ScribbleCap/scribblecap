# Pull requests

Every pull request, from maintainers, outside contributors and AI agents alike,
uses [the PR template](../../.github/pull_request_template.md). First-time
contributors are welcome: if a section is unclear, write what you know and ask
in the PR — a maintainer will help.

## Title

Same rules as a [commit subject](commits.md#subject-line-required): imperative,
capitalised, at most 72 characters, no trailing period, ending with the roadmap
task id or issue, e.g. `Add Windows Graphics Capture backend (M4-2)`.
PRs are squash-merged, so the title becomes the commit subject on `main`.
CI fails the PR until the title and its commits pass the
[automatic checks](commits.md#enforcement).

## Body

- Fill in every section. Write `None` or `N/A — <reason>` rather than deleting one.
- **Task**: link the roadmap task or issue. Substantial work without either
  should start with an issue or discussion first.
- **Acceptance criteria**: copy the task's criteria and tick each one met.
- **Validation**: state the commands you ran and the OSes you tested on. CI
  covers Linux, Windows and macOS; say which you did not test by hand.
- **Compatibility**, **Dependencies**, **Decisions and docs**: required even
  when the answer is `None`.
- Screenshots for visible UI changes; golden diffs reviewed for rendering changes.
- AI-assisted PRs end with the tool's attribution line; the author remains
  responsible for correctness, provenance and licensing.

## Scope and review

- One task per PR; no drive-by refactors. Split large work into stacked PRs.
- Open as draft while work is incomplete or waiting on a dependency, and name
  that dependency.
- A PR is ready for review only when CI passes and every checklist box is
  ticked. Maintainers may close PRs that ignore the template after asking once.
- Resolve review threads by pushing a fix or replying; do not force-push over
  a review in progress without saying so.
