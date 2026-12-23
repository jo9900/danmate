import { getCurrentWindow } from "@tauri-apps/api/window";
import { confirm } from "@tauri-apps/plugin-dialog";
import type { UnlistenFn } from "@tauri-apps/api/event";

/**
 * Asks before the main window closes whenever `question` returns a text;
 * closing goes ahead when it returns null or the user confirms.
 */
export async function guardWindowClose(
  question: () => { title: string; message: string } | null,
): Promise<UnlistenFn> {
  // Async so that running outside the desktop app rejects instead of throwing into the caller.
  return getCurrentWindow().onCloseRequested(async (event) => {
    const asked = question();
    if (asked === null) return;
    // A dialog that cannot be shown must never leave the window impossible to close.
    const isConfirmed = await confirm(asked.message, { title: asked.title, kind: "warning" }).catch(() => true);
    if (!isConfirmed) event.preventDefault();
  });
}
