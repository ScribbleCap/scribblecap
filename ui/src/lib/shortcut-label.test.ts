import { describe, expect, it } from 'vitest';
import type { BackgroundStatus } from './background';
import { captureShortcut, shortcutLabel } from './shortcut-label';

describe('shortcutLabel', () => {
  it.each([
    ['CmdOrCtrl+Shift+Digit2', 'macos', '⇧⌘2'],
    ['CmdOrCtrl+Shift+Digit2', 'windows', 'Ctrl+Shift+2'],
    ['CmdOrCtrl+Shift+Digit2', 'linux', 'Ctrl+Shift+2'],
    ['super+alt+ctrl+shift+KeyX', 'macos', '⌃⌥⇧⌘X'],
    ['Super+KeyS', 'windows', 'Win+S'],
    ['Super+KeyS', 'linux', 'Super+S'],
    ['option + command + a', 'macos', '⌥⌘A'],
    ['Alt+ArrowUp', 'linux', 'Alt+↑'],
    ['Ctrl+Comma', 'windows', 'Ctrl+,'],
    ['Ctrl+Numpad4', 'windows', 'Ctrl+Numpad 4'],
    ['PrintScreen', 'windows', 'Print Screen'],
    ['F13', 'macos', 'F13'],
  ])('writes %s on %s as %s', (value, platform, label) => expect(shortcutLabel(value, platform)).toBe(label));
  it('keeps the name of a key it does not know', () => {
    expect(shortcutLabel('CmdOrCtrl+MediaPlay', 'macos')).toBe('⌘MediaPlay');
    expect(shortcutLabel('CmdOrCtrl+MediaPlay', 'windows')).toBe('Ctrl+MediaPlay');
  });
  it.each(['Press <Control><Shift>2', 'Meta+Shift+2', 'Ctrl+Shift', 'Ctrl+', ''])('leaves %j as it is', value =>
    expect(shortcutLabel(value, 'linux')).toBe(value));
});

describe('captureShortcut', () => {
  const status: BackgroundStatus = { trayAvailable: true, hotkeyAvailable: true, hotkeyError: null, hotkeyDescription: 'CmdOrCtrl+Shift+Digit2', trayNote: null, platform: 'macos' };
  it('shows a registered shortcut, also after a failed attempt to change it', () => {
    expect(captureShortcut(status)).toBe('⇧⌘2');
    expect(captureShortcut({ ...status, hotkeyError: 'Already in use' })).toBe('⇧⌘2');
  });
  it('shows nothing when no shortcut is registered', () => {
    expect(captureShortcut(null)).toBeNull();
    expect(captureShortcut({ ...status, hotkeyDescription: null, hotkeyError: 'Already in use' })).toBeNull();
    expect(captureShortcut({ ...status, hotkeyAvailable: false })).toBeNull();
  });
});
