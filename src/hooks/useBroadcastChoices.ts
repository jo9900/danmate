import { useCallback } from "react";
import type { SoundInput } from "../services/broadcast";
import { SETTING_KEYS } from "../stores/settingKeys";
import {
  DEFAULT_QUALITY,
  isSameInput,
  type Quality,
  type SavedSound,
} from "../utils/broadcast";
import { useSetting } from "./useSetting";

const NO_SOUNDS: SavedSound[] = [];

export const useQuality = () => useSetting<Quality>(SETTING_KEYS.broadcastQuality, DEFAULT_QUALITY);
export const useFade = () => useSetting<boolean>(SETTING_KEYS.broadcastFade, true);

export interface NewSound {
  input: SoundInput;
  label: string;
  isOutput: boolean;
}

interface UseSoundsResult {
  sounds: SavedSound[];
  isLoaded: boolean;
  add: (sound: NewSound) => void;
  change: (id: string, patch: Partial<Pick<SavedSound, "volume" | "isMuted">>) => void;
  remove: (id: string) => void;
}

/** The sounds the streamer added, in the order they were added. */
export function useSounds(): UseSoundsResult {
  const [sounds, setSounds, isLoaded] = useSetting<SavedSound[]>(SETTING_KEYS.broadcastSounds, NO_SOUNDS);
  const add = useCallback(
    (sound: NewSound) => {
      if (sounds.some((other) => isSameInput(other.input, sound.input))) return;
      setSounds([...sounds, { ...sound, id: crypto.randomUUID(), volume: 1, isMuted: false }]);
    },
    [sounds, setSounds],
  );
  const change = useCallback<UseSoundsResult["change"]>(
    (id, patch) => setSounds(sounds.map((sound) => (sound.id === id ? { ...sound, ...patch } : sound))),
    [sounds, setSounds],
  );
  const remove = useCallback((id: string) => setSounds(sounds.filter((sound) => sound.id !== id)), [sounds, setSounds]);
  return { sounds, isLoaded, add, change, remove };
}
