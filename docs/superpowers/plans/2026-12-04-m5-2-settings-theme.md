# M5-2 Settings: theme choice and HiDPI — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** System/Light/Dark appearance setting applied to native window and CSS, plus canvas sharpness on display-density changes.

**Architecture:** `theme` field in the existing Rust `Settings` JSON; a new command applies it with Tauri `set_theme` and returns settings. The UI sets `data-theme` on `<html>`; CSS forces tokens for light/dark. The canvas density is tracked by a small `ui/src/lib/pixel-ratio.ts` watcher.

**Tech Stack:** Rust + Tauri 2, Svelte 5 + TypeScript, Vitest. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-04-m5-2-settings-theme-design.md`

## Global Constraints
- Values: `"system"` (default) | `"light"` | `"dark"`; serde camelCase field `theme`.
- Missing/unknown value loads as `"system"`; never fail startup over it.
- No new dependencies. No `light-dark()` CSS.
- Tray/menu-bar icon keeps following the **system** appearance (the OS menu bar/taskbar colour), not the app choice.
- All AGENTS.md commands pass.

## Review Focus
1. Settings file with `"theme":"purple"` or old file without `theme` → loads as system, other fields kept.
2. Switching Dark → System while the OS is light → tokens and title bar return to light (attribute removed, `set_theme(None)`).
3. Canvas repaints after a manual theme change (not only on OS change).
4. Density change 2 → 1 → 2 keeps re-arming the listener (not one-shot).
5. Tray icon after forcing app Dark on a light OS stays the light-menu-bar variant.

---

### Task 1: Rust setting and command

**Files:**
- Modify: `app/src/settings.rs` (Settings struct, Default, new command, tests module)
- Modify: `app/src/main.rs` (register command; apply theme at setup)
- Modify: `app/src/background.rs:378` (`theme_changed` uses system theme)

**Interfaces:**
- Produces: `pub enum ThemeChoice { System, Light, Dark }` (serde `lowercase`, `#[serde(other)]`-style fallback to System via custom deserialize or `default`), field `pub theme: ThemeChoice` on `Settings`.
- Produces: `pub fn apply_theme(app: &AppHandle, choice: ThemeChoice)` → `app.set_theme(match {System=>None, Light=>Some(Theme::Light), Dark=>Some(Theme::Dark)})`.
- Produces command: `shell_set_theme(theme: ThemeChoice) -> Result<Settings, String>` — saves, applies, returns settings.

- [ ] **Step 1: Failing tests** in `settings.rs` tests:
  - `theme_defaults_to_system`: `load` of `{"autoSave":true}` → `theme == ThemeChoice::System`, `auto_save == true`.
  - `unknown_theme_falls_back`: `{"autoSave":true,"theme":"purple"}` → System and `auto_save == true` (the existing test at line ~238 writes `"theme":"dark"`; update its expectation to Dark).
  - `theme_round_trips`: save Dark, load → Dark; JSON contains `"theme":"dark"`.
- [ ] **Step 2:** `cargo test -p scribblecap-app settings` → FAIL.
- [ ] **Step 3:** Implement enum, field, `apply_theme`, `shell_set_theme`; call `apply_theme` in setup after settings load; register command and add it to the capability/permission list used by the other `shell_*` settings commands.
- [ ] **Step 4:** In `theme_changed`, decide `dark` from the OS rather than `window.theme()` (which now reports the forced theme): track the latest `WindowEvent::ThemeChanged` only while choice is System, else keep last known system value; store it in `Runtime` as `system_dark: Mutex<bool>`. Keep behaviour identical when choice is System.
- [ ] **Step 5:** `cargo test -p scribblecap-app` and clippy → PASS.
- [ ] **Step 6:** Commit `Add theme setting and apply it to the native window (M5-2)`.

### Task 2: UI theme application and Settings control

**Files:**
- Create: `ui/src/lib/theme.ts`, `ui/src/lib/theme.test.ts`
- Modify: `ui/src/style.css` (forced token blocks)
- Modify: `ui/src/lib/capture.ts:27` (`theme?: ThemeChoice` on `CaptureSettings`)
- Modify: `ui/src/lib/SettingsPanel.svelte`, `SettingsPanel.test.ts`
- Modify: `ui/src/App.svelte` (apply at start; bump `theme` repaint counter)

**Interfaces:**
- Produces: `export type ThemeChoice = 'system'|'light'|'dark'`;
  `export function applyTheme(choice: ThemeChoice, root = document.documentElement): void` (system removes `data-theme`, else sets it);
  `export function setTheme(choice: ThemeChoice): Promise<CaptureSettings>` (invokes `shell_set_theme`; in browser preview just applies and resolves current settings);
  `export function onThemeApplied(listener: () => void): () => void` (called after every `applyTheme`).

- [ ] **Step 1: Failing tests** `theme.test.ts`:
  - `applyTheme('dark')` → `root.dataset.theme === 'dark'`; then `applyTheme('system')` → `!('theme' in root.dataset)`.
  - listener from `onThemeApplied` called once per `applyTheme`; unsubscribe stops it.
  `SettingsPanel.test.ts`: renders a group labelled "Appearance" with radios System/Light/Dark; settings with `theme:'dark'` checks Dark; choosing Light calls `shell_set_theme` with `{theme:'light'}` and sets `data-theme="light"`; invoke rejection shows the error and restores the previous radio.
- [ ] **Step 2:** `pnpm --dir ui test` → FAIL.
- [ ] **Step 3:** CSS: move dark tokens into a shared rule `:root[data-theme="dark"]` plus `@media (prefers-color-scheme: dark) { :root:not([data-theme="light"]) {…} }`; `:root[data-theme="light"] { color-scheme: light }`, `:root[data-theme="dark"] { color-scheme: dark }`. Implement `theme.ts`; Appearance radio group (`role="radiogroup"`, keyboard via native radios) in SettingsPanel above capture options; App calls `applyTheme(settings.theme ?? 'system')` after its initial settings load and subscribes `onThemeApplied(() => theme++)`.
- [ ] **Step 4:** `pnpm --dir ui lint && pnpm --dir ui test` → PASS.
- [ ] **Step 5:** Commit `Add Appearance setting to the editor (M5-2)`.

### Task 3: Display-density tracking

**Files:**
- Create: `ui/src/lib/pixel-ratio.ts`, `ui/src/lib/pixel-ratio.test.ts`
- Modify: `ui/src/App.svelte:637-650` (use watcher; keep ResizeObserver update)

**Interfaces:**
- Produces: `export function watchPixelRatio(onChange: (ratio: number) => void, win: Pick<Window,'devicePixelRatio'|'matchMedia'> = window): () => void` — calls `matchMedia(\`(resolution: ${ratio}dppx)\`)`, on `change` reports the new `devicePixelRatio || 1` and re-arms with the new value; returns stop.

- [ ] **Step 1: Failing tests** with a fake `win`: ratio 2 → change to 1 → `onChange(1)`, new query `(resolution: 1dppx)`; → 1.5 → `onChange(1.5)`; stop removes the current listener; missing `matchMedia` → no throw, no calls.
- [ ] **Step 2:** run → FAIL. **Step 3:** implement; App sets `ratio` from it and stops it on unmount. **Step 4:** run → PASS.
- [ ] **Step 5:** Commit `Keep the canvas sharp when moving between displays (M5-2)`.

### Task 4: Docs and roadmap

**Files:** `docs/app-shell.md` (new "Appearance and display density (M5-2)" section), `docs/design-review.md` (D1 row: native title bar follows setting, check pending), `docs/manual-testing.md` (section 9: dark/light/system title bar per OS, tray stays system-coloured, mixed-density move, 125%/150% Windows and Linux fractional scaling), `docs/roadmap.md` (M5-2 `[~]` with branch and pending manual checks).

- [ ] **Step 1:** Write docs. **Step 2:** Run every AGENTS.md command; all pass. **Step 3:** Commit `Document appearance setting and display checks (M5-2)`.
