import { describe, expect, it } from "vitest";
import {
  findShortcutConflicts,
  formatShortcut,
  normalizeShortcut,
  shortcutFromKeyPress,
  type KeyPress,
} from "./shortcut";

const NO_MODIFIERS = { ctrlKey: false, metaKey: false, altKey: false, shiftKey: false };

function press(code: string, modifiers: Partial<KeyPress> = {}): KeyPress {
  return { ...NO_MODIFIERS, ...modifiers, code };
}

describe("normalizeShortcut", () => {
  it("orders modifiers and upper-cases the key", () => {
    expect(normalizeShortcut("shift+cmdorctrl+l")).toBe("CmdOrCtrl+Shift+L");
    expect(normalizeShortcut("Shift + Alt + Ctrl + k")).toBe("CmdOrCtrl+Alt+Shift+K");
  });

  it("maps every spelling of the main modifier to CmdOrCtrl", () => {
    for (const name of ["Cmd", "Command", "Ctrl", "Control", "CommandOrControl", "Meta", "Super"]) {
      expect(normalizeShortcut(`${name}+P`)).toBe("CmdOrCtrl+P");
    }
    expect(normalizeShortcut("Option+F5")).toBe("Alt+F5");
  });

  it("collapses a repeated modifier", () => {
    expect(normalizeShortcut("Ctrl+Cmd+D")).toBe("CmdOrCtrl+D");
  });

  it("accepts named keys", () => {
    expect(normalizeShortcut("ctrl+space")).toBe("CmdOrCtrl+Space");
    expect(normalizeShortcut("alt+up")).toBe("Alt+Up");
  });

  it("rejects shortcuts without a modifier, without a key, or with two keys", () => {
    for (const raw of ["L", "Ctrl+Shift", "Ctrl+A+B", "", "Ctrl+F13", "Ctrl+Enter"]) {
      expect(normalizeShortcut(raw)).toBeNull();
    }
  });
});

describe("shortcutFromKeyPress", () => {
  it("builds the canonical shortcut from a key press", () => {
    expect(shortcutFromKeyPress(press("KeyL", { metaKey: true, shiftKey: true }))).toBe("CmdOrCtrl+Shift+L");
    expect(shortcutFromKeyPress(press("Digit3", { ctrlKey: true, altKey: true }))).toBe("CmdOrCtrl+Alt+3");
    expect(shortcutFromKeyPress(press("ArrowUp", { altKey: true }))).toBe("Alt+Up");
    expect(shortcutFromKeyPress(press("F9", { shiftKey: true }))).toBe("Shift+F9");
  });

  it("waits while only modifiers are held", () => {
    expect(shortcutFromKeyPress(press("ShiftLeft", { shiftKey: true }))).toBeNull();
    expect(shortcutFromKeyPress(press("MetaLeft", { metaKey: true }))).toBeNull();
  });

  it("needs at least one modifier", () => {
    expect(shortcutFromKeyPress(press("KeyL"))).toBeNull();
  });

  it("always yields a shortcut that is already normalised", () => {
    const shortcut = shortcutFromKeyPress(press("KeyK", { ctrlKey: true, shiftKey: true, altKey: true }));
    expect(shortcut).not.toBeNull();
    expect(normalizeShortcut(shortcut as string)).toBe(shortcut);
  });
});

describe("formatShortcut", () => {
  it("uses symbols on macOS and names elsewhere", () => {
    expect(formatShortcut("CmdOrCtrl+Shift+L", true)).toBe("\u2318\u21E7L");
    expect(formatShortcut("CmdOrCtrl+Shift+L", false)).toBe("Ctrl+Shift+L");
    expect(formatShortcut("Alt+F5", false)).toBe("Alt+F5");
  });
});

describe("findShortcutConflicts", () => {
  it("names every entry that shares a shortcut", () => {
    const conflicts = findShortcutConflicts({ a: "CmdOrCtrl+L", b: "CmdOrCtrl+D", c: "CmdOrCtrl+L" });
    expect(conflicts.sort()).toEqual(["a", "c"]);
  });

  it("is empty when all shortcuts differ", () => {
    expect(findShortcutConflicts({ a: "CmdOrCtrl+L", b: "CmdOrCtrl+D" })).toEqual([]);
  });
});
