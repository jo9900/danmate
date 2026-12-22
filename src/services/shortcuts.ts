import { register, unregister } from "@tauri-apps/plugin-global-shortcut";

/** Registers a system-wide shortcut; the handler runs once per key press. */
export function registerShortcut(shortcut: string, onPress: () => void): Promise<void> {
  return register(shortcut, (event) => {
    if (event.state === "Pressed") onPress();
  });
}

export const unregisterShortcut = (shortcut: string) => unregister(shortcut);
