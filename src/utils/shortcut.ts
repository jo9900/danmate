const MODIFIERS = ["CmdOrCtrl", "Alt", "Shift"] as const;
type Modifier = (typeof MODIFIERS)[number];

const MODIFIER_ALIASES: Record<string, Modifier> = {
  cmdorctrl: "CmdOrCtrl",
  commandorcontrol: "CmdOrCtrl",
  cmd: "CmdOrCtrl",
  command: "CmdOrCtrl",
  ctrl: "CmdOrCtrl",
  control: "CmdOrCtrl",
  meta: "CmdOrCtrl",
  super: "CmdOrCtrl",
  alt: "Alt",
  option: "Alt",
  shift: "Shift",
};

const NAMED_KEYS: Record<string, string> = {
  space: "Space",
  up: "Up",
  down: "Down",
  left: "Left",
  right: "Right",
};

const MAC_SYMBOLS: Record<Modifier, string> = { CmdOrCtrl: "\u2318", Alt: "\u2325", Shift: "\u21E7" };
const WINDOWS_NAMES: Record<Modifier, string> = { CmdOrCtrl: "Ctrl", Alt: "Alt", Shift: "Shift" };

export interface KeyPress {
  code: string;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

function normalizeKey(raw: string): string | null {
  if (/^[a-z0-9]$/i.test(raw)) return raw.toUpperCase();
  if (/^f([1-9]|1[0-2])$/i.test(raw)) return raw.toUpperCase();
  return NAMED_KEYS[raw.toLowerCase()] ?? null;
}

function joinShortcut(modifiers: ReadonlySet<Modifier>, key: string): string {
  return [...MODIFIERS.filter((modifier) => modifiers.has(modifier)), key].join("+");
}

/**
 * Canonical form of a shortcut: modifiers in a fixed order, then one key
 * (`CmdOrCtrl+Shift+L`). Null when there is no modifier or not exactly one key.
 */
export function normalizeShortcut(raw: string): string | null {
  const parts = raw.split("+").map((part) => part.trim());
  const modifiers = new Set<Modifier>();
  const keys: string[] = [];
  for (const part of parts) {
    const modifier = MODIFIER_ALIASES[part.toLowerCase()];
    if (modifier) modifiers.add(modifier);
    else keys.push(part);
  }
  if (modifiers.size === 0 || keys.length !== 1) return null;
  const key = normalizeKey(keys[0]);
  return key ? joinShortcut(modifiers, key) : null;
}

function keyFromCode(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return code.slice(5);
  if (code.startsWith("Arrow")) return normalizeKey(code.slice(5));
  return normalizeKey(code);
}

/** The shortcut a key press stands for; null while only modifiers are held or the key is not supported. */
export function shortcutFromKeyPress(press: KeyPress): string | null {
  const key = keyFromCode(press.code);
  if (!key) return null;
  const modifiers = new Set<Modifier>();
  if (press.ctrlKey || press.metaKey) modifiers.add("CmdOrCtrl");
  if (press.altKey) modifiers.add("Alt");
  if (press.shiftKey) modifiers.add("Shift");
  if (modifiers.size === 0) return null;
  return joinShortcut(modifiers, key);
}

/** How a canonical shortcut is shown to the user on each platform. */
export function formatShortcut(shortcut: string, isMac: boolean): string {
  const parts = shortcut.split("+");
  const key = parts[parts.length - 1];
  const modifiers = MODIFIERS.filter((modifier) => parts.includes(modifier));
  if (isMac) return `${modifiers.map((modifier) => MAC_SYMBOLS[modifier]).join("")}${key}`;
  return [...modifiers.map((modifier) => WINDOWS_NAMES[modifier]), key].join("+");
}

/** Names of the entries whose shortcut is also bound to another entry. */
export function findShortcutConflicts<T extends string>(bindings: Record<T, string>): T[] {
  const entries = Object.entries(bindings) as [T, string][];
  return entries
    .filter(([name, shortcut]) => entries.some(([other, otherShortcut]) => other !== name && otherShortcut === shortcut))
    .map(([name]) => name);
}
