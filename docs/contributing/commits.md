# Commit messages

These rules apply to every commit merged into `main`, from maintainers, outside
contributors and AI agents alike. Maintainers may ask you to reword commits
before merging; squash-merge titles follow the same rules.

Use the template: `git config commit.template .gitmessage`.

## Format

```text
Add Windows Graphics Capture backend (M4-2)

Use the Windows.Graphics.Capture API behind cfg(windows) so window
captures work even when covered. Displays and regions fall back to
DXGI duplication on Windows 10 builds older than 1903.

Refs: #41
Co-Authored-By: Jane Doe <jane@example.com>
```

## Subject line (required)

- Imperative mood: "Add", "Fix", "Remove" — not "Added", "Fixes", "Adding".
- Capitalised, at most 72 characters, no trailing period.
- No type prefixes (`feat:`, `fix:`, `chore:`) and no emoji.
- End with the work it belongs to, in parentheses: the roadmap task id
  `(M4-2)` or the issue `(#123)`. Omit only for trivial changes with neither
  (a typo, a dependency bump by Dependabot).

## Body

- Required unless the subject says everything.
- Separated from the subject by a blank line; wrapped at 72 columns.
- Explain what changed and why; leave the "how" to the diff. No file lists.
- Name new dependencies with their licence, and any file-format change or
  decision record (`decision 0012`).

## Trailers

After a blank line, one per line:

- `Closes: #123` only when the commit fully resolves the issue, else `Refs: #123`.
- `Co-Authored-By: Name <email>` for every co-author, including AI tools used
  to write the change.

## Content

- One logical change per commit; its tests and docs go in the same commit.
- Each commit should build and pass tests on its own.
- Never include secrets, personal images, private logs, anything from `re-work/`,
  or Skitch/Evernote code, assets or branding — not in the diff and not in the
  message.

## Enforcement

The `Commit and PR title rules` workflow
([message-lint.yml](../../.github/workflows/message-lint.yml)) checks every pull
request's title and the non-merge commits in it, and fails the PR on:

- a subject over 72 characters, starting lowercase or with an emoji, a type
  prefix (`feat:`), a non-imperative first word (`Added`, `Fixing`, `Fixes`) or
  ending in punctuation;
- a missing blank line after the subject, or body lines over 72 characters
  (lines with URLs and trailers are exempt);
- a PR title that does not end with `(TASK-ID)` or `(#issue)`. On commits a
  missing reference is only a warning.

Bot PRs and bot commits (Dependabot) are skipped. To fix a failure, reword the
commits (`git commit --amend`, or an interactive rebase) and force-push, or edit
the PR title; either re-runs the check. The rules live in
[message-lint.cjs](../../.github/scripts/message-lint.cjs); tests run in CI.
