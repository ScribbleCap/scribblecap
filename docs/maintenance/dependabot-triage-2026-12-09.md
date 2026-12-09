# Dependency triage — 2026-12-09

No dependency PRs were merged or alerts dismissed during this triage.

| Item | Evidence | Disposition |
| --- | --- | --- |
| [Minimatch alert 5](https://github.com/ScribbleCap/scribblecap/security/dependabot/5) | Development-only transitive dependency 11.0.9; patched from 11.0.10. [PR 45](https://github.com/ScribbleCap/scribblecap/pull/45) selects 11.0.12 and passed Linux, Windows, macOS and CodeQL. | Prioritize maintainer review/merge. Keep the alert open until the lockfile fix reaches main. |
| [glib alert 2](https://github.com/ScribbleCap/scribblecap/security/dependabot/2) | Runtime glib 0.18.5 through the Linux GTK/Tauri stack; the advisory fixes `VariantStrIter` in 0.20.0. | Keep open. A standalone 0.20 dependency does not replace GTK's 0.18 dependency. Follow a compatible upstream stack update or a reviewed backport; do not dismiss without proving reachability or mitigating the affected implementation. |
| [UI update PR 43](https://github.com/ScribbleCap/scribblecap/pull/43) | All three platform jobs and CodeQL passed. | Ready for maintainer review, separately from the security lockfile update. Recheck CI after any rebase. |
| [Windows update PR 42](https://github.com/ScribbleCap/scribblecap/pull/42) | Windows CI fails; Linux/macOS pass. Tauri still returns `windows` 0.62 HWND while the updated app expects 0.101 HWND. The new collection conversion also requires bounds not satisfied by `IStorageItem`. | Do not merge. Requires a coordinated API migration, not just grouping versions. Preserve explicit handle ownership and WinRT threading rules; do not add unsafe Send/Sync implementations to silence the collection error. |

The Windows failure is visible in [the failing job](https://github.com/ScribbleCap/scribblecap/actions/runs/48422268312/job/148726603762).
The glib advisory is [RUSTSEC-2024-0429](https://rustsec.org/advisories/RUSTSEC-2024-0429.html).

Cookie alert 4, cross-spawn alert 3 and the earlier minimatch alert 1 are already
reported fixed by GitHub. Do not reopen or dismiss those as part of this work.

## Branch cleanup

Only remote branch tips proved to be ancestors of current main are candidates for
removal. Protect main, every open-PR branch and the active settings branch with
uncommitted work. Keep local branches and worktrees. Unmerged branch names alone
are insufficient evidence that work can be deleted.

The maintainer explicitly approved the 42-branch list. All 42 remote tips were
rechecked and deleted; local branches, open-PR branches and the active settings
branch were retained. Recovery commit IDs are recorded in
`removed-branches-2026-12-09.json`; each commit remains reachable from main.
