import { invoke } from '@tauri-apps/api/core';
import type { CaptureSettings } from './capture';
import type { Style } from './shapes';

export type Theme = 'system' | 'light' | 'dark';
export type ExportFormat = 'png' | 'jpeg' | 'webp';
/** The preferences saved together by the Settings dialog (M5-2). */
export interface Preferences {
  theme: Theme;
  exportFormat: ExportFormat;
  toolColor: string;
  toolWidth: number;
  hideEditorOnCapture: boolean;
  showTrayIcon: boolean;
}
export type AppSettings = CaptureSettings & Partial<Preferences>;

export const DEFAULT_PREFERENCES: Preferences = {
  theme: 'system', exportFormat: 'png', toolColor: '#e5194a', toolWidth: 6, hideEditorOnCapture: true, showTrayIcon: true,
};
export const TOOL_WIDTHS = [2, 4, 6, 10, 16];

/** Fills in anything an older settings file does not hold. */
export function preferencesOf(settings: Partial<Preferences> | null | undefined): Preferences {
  const merged = { ...DEFAULT_PREFERENCES };
  for (const key of Object.keys(DEFAULT_PREFERENCES) as (keyof Preferences)[]) {
    const value = settings?.[key];
    if (value !== undefined && value !== null) (merged as Record<string, unknown>)[key] = value;
  }
  return merged;
}
export function toolStyle(preferences: Preferences): Style {
  return { color: preferences.toolColor, width: preferences.toolWidth };
}

/** `data-theme` on the root overrides the system scheme in CSS; System removes it. */
export function applyTheme(theme: Theme, root: HTMLElement = document.documentElement): void {
  if (theme === 'light' || theme === 'dark') root.dataset.theme = theme;
  else delete root.dataset.theme;
}

export function setPreferences(preferences: Preferences): Promise<AppSettings> {
  return invoke<AppSettings>('shell_set_preferences', { preferences });
}
export function resetSettings(): Promise<AppSettings> {
  return invoke<AppSettings>('shell_reset_settings');
}

/**
 * Calls `changed` when the window moves to a display with another scale factor.
 * A resolution media query only fires once, so it is re-armed after every change.
 */
export function watchPixelRatio(changed: () => void, view: Window = window): () => void {
  let stop = () => {};
  let active = true;
  const arm = () => {
    if (!active || !view.matchMedia) return;
    const query = view.matchMedia(`(resolution: ${view.devicePixelRatio || 1}dppx)`);
    const onChange = () => { stop(); changed(); arm(); };
    query.addEventListener?.('change', onChange);
    stop = () => query.removeEventListener?.('change', onChange);
  };
  arm();
  return () => { active = false; stop(); };
}
