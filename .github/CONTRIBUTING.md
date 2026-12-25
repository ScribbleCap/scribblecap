# Contributing to ScribbleCap

ScribbleCap is an early-stage desktop capture and annotation app. Read the
[vision](../docs/vision.md), [roadmap](../docs/roadmap.md),
[architecture](../docs/architecture.md) and [AGENTS.md](../AGENTS.md) before starting.
The working rules apply to human and AI-assisted contributions alike.

## Choose a task

Pick one roadmap task with completed dependencies, or a GitHub issue. Comment on the
issue or open a [discussion](https://github.com/ScribbleCap/scribblecap/discussions)
to coordinate substantial work and resolve ambiguous requirements before coding.
Keep each PR scoped to one task; leave unrelated refactoring for another change.

Use the bug and feature forms for actionable reports. Questions and early ideas
belong in Discussions. Follow [SECURITY.md](SECURITY.md) for vulnerabilities.

## Set up and validate

Install Rust through rustup and use the pinned `rust-toolchain.toml`. Use the Node
version in `ui/.node-version` and pnpm version in `ui/package.json` (`packageManager`).
Linux also needs the [Tauri 2 system prerequisites](https://v2.tauri.app/start/prerequisites/).

Run the [commands in AGENTS.md](../AGENTS.md#commands) from the repository root.
Build the UI before Rust: the app embeds `ui/dist`. Run UI lint, tests and build,
then Rust formatting, Clippy and workspace tests. CI checks Linux, Windows and macOS;
report which platforms you actually tested locally.

Write tests first where practical and meet the task's acceptance criteria. Add
meaningful regression tests for fixes. Format changes need round-trip validation;
rendering changes need appropriate visual checks. Verify destructive redaction
does not leave recoverable source data in saved resources.

## Implementation rules

- Keep `crates/core` free of UI frameworks and operating-system APIs.
- Keep saved editable files viewable as ordinary images or PDFs.
- Update documentation with behavior, architecture or format changes, and mark a
  roadmap task done only when its acceptance criteria are met. Respect a task's
  explicit file restrictions; mention any deferred roadmap update in the PR.
- Explain hard-to-reverse choices in the PR description and the relevant doc.
  Never edit an accepted decision; supersede it.
- Check new dependencies for compatibility with MIT OR Apache-2.0 and list their
  licences in the PR.

## Clean-room contributions

Implement behavior independently, from this repository's docs, public documentation and
your own testing. Never use anything that comes from decompiled code: not the code, and
not constants, formulas, algorithms, geometry or file-format details taken from it. Never
copy Evernote/Skitch images, sounds, fonts or branding. Cite the source of any published
algorithm you implement.

If you have seen decompiled Skitch code or notes made from it, say so in the pull request
and leave the areas they cover to someone who has not. Never commit such material or a
copy of `Skitch.app`. Create original artwork and use synthetic or appropriately licensed
test inputs. The full rule is in [AGENTS.md](../AGENTS.md#hard-rules).

You are responsible for reviewing AI-assisted work for correctness, provenance and
licensing under the same rules.

## Open a pull request

Work on a branch. Commit messages must follow the
[commit rules](../docs/contributing/commits.md) (`git config commit.template .gitmessage`
loads the template), and pull requests the [PR rules](../docs/contributing/pull-requests.md).
Fill in every section of the PR template. Explain the problem, resulting
behavior, validation and any file-compatibility or dependency changes. Include
screenshots for visible UI changes where useful. Draft PRs are welcome for work
awaiting dependencies; identify those dependencies clearly.

Only commit files intended for the change. Do not include secrets, personal images
or private logs. Follow the [Code of Conduct](CODE_OF_CONDUCT.md).

Contributions are dual licensed under MIT OR Apache-2.0, as described in the
[README](../README.md#license).
