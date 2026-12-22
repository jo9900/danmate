/** The error shape every backend command rejects with. */
export interface CommandError {
  code: string;
  detail?: string;
}

const FALLBACK_CODE = "unexpected";

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

/** Turns whatever a rejected `invoke` threw into a `CommandError`. */
export function toCommandError(reason: unknown): CommandError {
  if (isRecord(reason) && typeof reason.code === "string") {
    return typeof reason.detail === "string" ? { code: reason.code, detail: reason.detail } : { code: reason.code };
  }
  if (typeof reason === "string" && reason.length > 0) return { code: FALLBACK_CODE, detail: reason };
  if (reason instanceof Error && reason.message.length > 0) return { code: FALLBACK_CODE, detail: reason.message };
  return { code: FALLBACK_CODE };
}
