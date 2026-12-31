# UI design

ScribbleCap should feel like a native app on macOS, Windows and Linux, not a website in
a window. The window frame should disappear: the user's image and a few bold annotation
colours are the only loud things on screen. Layout and tool behaviour are in
[editor.md](editor.md).

## Principles

- Follow the system light or dark setting unless the user picks a theme.
- Use the system accent colour for focus, the selected tool and selection handles. Pink
  is for annotations only: the main button of a screen or dialog uses the accent colour,
  and Capture in the title bar is a quiet button.
- Use quiet buttons in toolbars, and show each tool's name under its icon. No logo or
  app name in the window.
- Show only the current platform's shortcut labels: ⌘O on macOS, Ctrl+O elsewhere.
- Keep the canvas one colour per theme, darker than the window chrome, with a visible
  edge around the image.
- Keep the image fitted while the window resizes, until the user zooms.
- Dragging the finished image out is the one distinctive control; everything else stays
  quiet and native.

## Colours

Prefer CSS system colours (`AccentColor`, `Canvas`, `CanvasText`).

| Token | Light | Dark | Use |
|---|---|---|---|
| `--chrome` | `#ECECEE` | `#2A2A2D` | Title bar and toolbar |
| `--stage` | `#D9DADD` | `#1C1C1E` | Area behind the image |
| `--ink` | `#1D1D1F` | `#ECECEE` | Interface text |
| `--hover` | `#E3E3E6` | `#3A3A3E` | Tool group background, hovered buttons |
| `--ink-2` | `#5E5E63` | `#A8A8AD` | Secondary text, inactive icons |
| `--accent` | `AccentColor` (fallback `#0A64D8`) | same | Focus, selected tool, handles |
| `--mark` | `#E5194A` | `#FF3A68` | Default annotation colour |

`--ink-2` keeps a contrast of at least 4.5:1 on every background it can sit on
(`ui/src/contrast.test.ts` checks this).

## Type

Use the system font of each OS: body 13px on macOS and 14px on Windows and Linux,
empty-state heading 20px semibold, no extra letter-spacing.

## Layout

One slim title bar on top, one status bar at the bottom and nothing on the sides, so
wide screenshots keep the full width. Capture comes first, at the top left, because it is
how most sessions start. Tools, colour and size, More and Share follow on the right. The
status bar uses readable 12–13px text.
