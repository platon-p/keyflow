// Turning key presses into a global hotkey spec for the Settings recorder.
// Specs use the `global-hotkey` crate's format: modifiers then a KeyboardEvent.code, joined by "+".

export type Recorded =
  /** Only modifiers are held so far; `label` shows them, e.g. "⌃⌥". */
  | { kind: "partial"; label: string }
  /** A key was pressed but can't be a hotkey; keep listening. */
  | { kind: "invalid"; label: string; message: string }
  | { kind: "done"; label: string; spec: string };

interface Modifier {
  symbol: string;
  spec: string;
  held: (e: KeyboardEvent) => boolean;
}

// Order as macOS shows them.
const MODIFIERS: Modifier[] = [
  { symbol: "⌃", spec: "control", held: (e) => e.ctrlKey },
  { symbol: "⌥", spec: "alt", held: (e) => e.altKey },
  { symbol: "⇧", spec: "shift", held: (e) => e.shiftKey },
  { symbol: "⌘", spec: "super", held: (e) => e.metaKey },
];

const MODIFIER_KEYS = new Set(["Control", "Alt", "Shift", "Meta", "CapsLock", "Fn"]);

const SYMBOLS: Record<string, string> = {
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
  Enter: "↩",
  Backspace: "⌫",
  Delete: "⌦",
  Tab: "⇥",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Semicolon: ";",
  Quote: "'",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Backquote: "`",
  Minus: "-",
  Equal: "=",
};

/** Physical keys the hotkey backend can register. */
const SUPPORTED =
  /^(Key[A-Z]|Digit\d|F([1-9]|1\d|20)|Space|Enter|Tab|Backspace|Delete|Home|End|PageUp|PageDown|Arrow(Up|Down|Left|Right)|Comma|Period|Slash|Semicolon|Quote|Bracket(Left|Right)|Backslash|Backquote|Minus|Equal)$/;

const FUNCTION_KEY = /^F\d+$/;

function keyLabel(code: string): string {
  return SYMBOLS[code] ?? code.replace(/^(Key|Digit)/, "");
}

/** Interprets a keydown while recording (Escape is handled by the caller). */
export function record(e: KeyboardEvent): Recorded {
  const held = MODIFIERS.filter((m) => m.held(e));
  const mods = held.map((m) => m.symbol).join("");
  if (MODIFIER_KEYS.has(e.key)) return { kind: "partial", label: mods };

  const label = mods + keyLabel(e.code);
  if (!SUPPORTED.test(e.code)) {
    return { kind: "invalid", label, message: "This key can't be used in a hotkey" };
  }
  const strong = e.metaKey || e.altKey || e.ctrlKey;
  if (!strong && !(held.length === 0 && FUNCTION_KEY.test(e.code))) {
    return { kind: "invalid", label, message: "Add ⌘, ⌥ or ⌃ — or use an F-key alone" };
  }
  const spec = [...held.map((m) => m.spec), e.code].join("+");
  return { kind: "done", label, spec };
}

export const DEFAULT_HOTKEY = "alt+Space";

// Shortcuts of command actions, in the same spec format (`Enter`, `control+KeyX`).

function parse(spec: string): { mods: Set<string>; code: string } {
  const parts = spec.split("+");
  const code = parts.pop() ?? "";
  return { mods: new Set(parts), code };
}

/** Display form, e.g. "⌃X", "↵". */
export function formatShortcut(spec: string): string {
  const { mods, code } = parse(spec);
  const symbols = MODIFIERS.filter((m) => mods.has(m.spec)).map((m) => m.symbol);
  return symbols.join("") + (code === "Enter" ? "↵" : keyLabel(code));
}

/** Whether the keydown is exactly this shortcut (physical key, so any layout works). */
export function matchesShortcut(e: KeyboardEvent, spec: string): boolean {
  const { mods, code } = parse(spec);
  const keyMatches = code === "Enter" ? e.key === "Enter" : e.code === code;
  return keyMatches && MODIFIERS.every((m) => m.held(e) === mods.has(m.spec));
}
