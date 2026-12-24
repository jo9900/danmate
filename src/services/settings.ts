import { LazyStore } from "@tauri-apps/plugin-store";

const store = new LazyStore("settings.json");

/** Non-secret settings only. Keys and logins go through `services/secrets`. */
export async function readSetting<T>(key: string, fallback: T): Promise<T> {
  const value = await store.get<T>(key);
  return value ?? fallback;
}

export async function writeSetting<T>(key: string, value: T): Promise<void> {
  await store.set(key, value);
  await store.save();
}

export async function deleteSettings(keys: readonly string[]): Promise<void> {
  for (const key of keys) await store.delete(key);
  await store.save();
}

export async function clearSettings(): Promise<void> {
  await store.clear();
  await store.save();
}
