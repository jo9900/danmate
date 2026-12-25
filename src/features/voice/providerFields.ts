import type { KeyedProviderId } from "../../services/tts";
import type { ProviderConfig, ProviderId } from "./types";

export type TextFieldKey = "voice" | "model" | "groupId" | "region" | "baseUrl";

export interface FieldSpec {
  key: TextFieldKey;
  isRequired?: boolean;
  /** Shares a row with the next half-width field. */
  isHalfWidth?: boolean;
}

export const PROVIDER_FIELDS: Record<KeyedProviderId, readonly FieldSpec[]> = {
  minimax: [
    { key: "groupId", isHalfWidth: true },
    { key: "model", isHalfWidth: true },
    { key: "voice", isRequired: true },
  ],
  azure: [
    { key: "region", isRequired: true, isHalfWidth: true },
    { key: "voice", isRequired: true, isHalfWidth: true },
  ],
  elevenlabs: [{ key: "model" }, { key: "voice", isRequired: true }],
  openai: [
    { key: "baseUrl" },
    { key: "model", isHalfWidth: true },
    { key: "voice", isRequired: true, isHalfWidth: true },
  ],
};

interface SpeedRange {
  min: number;
  max: number;
}

/** What each provider accepts; the backend clamps to the same limits. */
export const SPEED_RANGES: Record<ProviderId, SpeedRange> = {
  minimax: { min: 0.5, max: 2 },
  azure: { min: 0.5, max: 2 },
  elevenlabs: { min: 0.7, max: 1.2 },
  openai: { min: 0.5, max: 2 },
  melotts: { min: 0.5, max: 2 },
  system: { min: 0.5, max: 2 },
};

export function firstMissingField(provider: KeyedProviderId, config: ProviderConfig): TextFieldKey | null {
  const missing = PROVIDER_FIELDS[provider].find((field) => field.isRequired && config[field.key].trim() === "");
  return missing?.key ?? null;
}
