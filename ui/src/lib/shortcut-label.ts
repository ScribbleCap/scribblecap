import type { BackgroundStatus } from './background';

type Modifier = 'control' | 'alt' | 'shift' | 'super';
/** Each platform's own order and names. */
const MAC: [Modifier, string][] = [['control', '⌃'], ['alt', '⌥'], ['shift', '⇧'], ['super', '⌘']];
const others = (platform: string): [Modifier, string][] =>
  [['super', platform === 'windows' ? 'Win' : 'Super'], ['control', 'Ctrl'], ['alt', 'Alt'], ['shift', 'Shift']];
const KEYS: Record<string, string> = {
  BACKQUOTE: '`', BACKSLASH: '\\', BRACKETLEFT: '[', BRACKETRIGHT: ']', COMMA: ',', EQUAL: '=', MINUS: '-',
  PERIOD: '.', QUOTE: "'", SEMICOLON: ';', SLASH: '/', SPACE: 'Space', ENTER: 'Enter', TAB: 'Tab',
  ESCAPE: 'Esc', ESC: 'Esc', BACKSPACE: 'Backspace', DELETE: 'Delete', INSERT: 'Insert', HOME: 'Home', END: 'End',
  PAGEUP: 'Page Up', PAGEDOWN: 'Page Down', PRINTSCREEN: 'Print Screen',
  ARROWUP: '↑', UP: '↑', ARROWDOWN: '↓', DOWN: '↓', ARROWLEFT: '←', LEFT: '←', ARROWRIGHT: '→', RIGHT: '→',
};

function modifier(token: string, mac: boolean): Modifier | null {
  switch (token.toUpperCase()) {
    case 'CTRL': case 'CONTROL': return 'control';
    case 'ALT': case 'OPTION': return 'alt';
    case 'SHIFT': return 'shift';
    case 'CMD': case 'COMMAND': case 'SUPER': return 'super';
    case 'CMDORCTRL': case 'CMDORCONTROL': case 'COMMANDORCTRL': case 'COMMANDORCONTROL': return mac ? 'super' : 'control';
    default: return null;
  }
}
function keyLabel(token: string): string {
  const key = token.toUpperCase();
  const plain = /^(?:DIGIT(\d)|KEY([A-Z]))$/.exec(key);
  if (plain) return plain[1] ?? plain[2];
  const numpad = /^NUM(?:PAD)?(\d)$/.exec(key);
  if (numpad) return `Numpad ${numpad[1]}`;
  if (/^(?:[A-Z]|F\d{1,2})$/.test(key)) return key;
  return KEYS[key] ?? token;
}

/**
 * A stored shortcut such as `CmdOrCtrl+Shift+Digit2` as people read it: ⇧⌘2 on macOS,
 * Ctrl+Shift+2 elsewhere. An unknown key keeps its own name. Text that is not a list of
 * modifiers and one key (a Wayland portal's own description) is returned as it is.
 */
export function shortcutLabel(value: string, platform: string): string {
  const text = value.trim(), mac = platform === 'macos';
  const tokens = text.split('+').map(token => token.trim());
  const key = tokens.pop();
  const held = tokens.map(token => modifier(token, mac));
  if (!key || modifier(key, mac) || held.includes(null)) return text;
  const names = (mac ? MAC : others(platform)).filter(([name]) => held.includes(name)).map(([, label]) => label);
  return [...names, keyLabel(key)].join(mac ? '' : '+');
}

/**
 * The global capture shortcut that works right now, or null. The description is only set once
 * the system accepted a shortcut, and still names the old, working one when a change fails.
 */
export function captureShortcut(status: BackgroundStatus | null | undefined): string | null {
  if (!status?.hotkeyAvailable || !status.hotkeyDescription) return null;
  return shortcutLabel(status.hotkeyDescription, status.platform) || null;
}
