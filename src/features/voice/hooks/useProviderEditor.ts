import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toTtsError } from "../../../services/tts";
import type { SpeakHandle } from "../engine/voiceEngine";
import { canUseMelotts, useMelottsStore, whenMelottsStarted } from "../melottsStore";
import { firstMissingField } from "../providerFields";
import { buildSpeakRequest, speaker } from "../runtime";
import { useVoiceStore } from "../store";
import { MELOTTS_PROVIDER, isKeyedProvider, type ProviderConfig, type ProviderId } from "../types";
import { useErrorText } from "./useErrorText";

export interface EditorNotice {
  tone: "ok" | "error";
  text: string;
}

interface Problem {
  code: string;
  detail?: string;
}

export interface ProviderEditor {
  selected: ProviderId;
  draft: ProviderConfig;
  keyInput: string;
  /** Changes whenever a key is stored, so the key field can go back to its saved state. */
  keyRevision: number;
  notice: EditorNotice | null;
  isBusy: boolean;
  select(provider: ProviderId): void;
  change(patch: Partial<ProviderConfig>): void;
  setKeyInput(value: string): void;
  preview(): Promise<void>;
  save(): Promise<void>;
  removeKey(): Promise<void>;
}

/** Form state for the provider being edited. Call only after the voice settings have loaded. */
export function useProviderEditor(): ProviderEditor {
  const { t } = useTranslation("voice");
  const errorText = useErrorText();
  const settings = useVoiceStore((state) => state.settings);
  const hasKey = useVoiceStore((state) => state.hasKey);
  const { saveKey, removeKey: removeStoredKey, activateProvider, rememberVoice } = useVoiceStore.getState();

  const [selected, setSelected] = useState<ProviderId>(settings.activeProvider);
  const [draft, setDraft] = useState<ProviderConfig>(settings.providers[settings.activeProvider]);
  const [keyInput, setKeyInput] = useState("");
  const [keyRevision, setKeyRevision] = useState(0);
  const [notice, setNotice] = useState<EditorNotice | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const [previewHandle, setPreviewHandle] = useState<SpeakHandle | null>(null);

  const providerName = t(`providers.${selected}.name`);

  function findProblem(): Problem | null {
    if (selected === MELOTTS_PROVIDER && !canUseMelotts(useMelottsStore.getState().status)) return { code: "voiceMissing" };
    if (!isKeyedProvider(selected)) return null;
    if (!hasKey[selected] && keyInput.trim() === "") return { code: "keyRequired" };
    const missing = firstMissingField(selected, draft);
    if (!missing) return null;
    return { code: "fieldRequired", detail: t(`fields.${selected}.${missing}.label`) };
  }

  /** Validates the form and stores a newly typed key. Returns what went wrong, if anything. */
  async function prepare(): Promise<Problem | null> {
    const problem = findProblem();
    if (problem) return problem;
    if (!isKeyedProvider(selected) || keyInput.trim() === "") return null;
    try {
      await saveKey(selected, keyInput);
      setKeyInput("");
      setKeyRevision((revision) => revision + 1);
      return null;
    } catch {
      return { code: "keychain" };
    }
  }

  function problemText(problem: Problem): string {
    if (problem.code === "fieldRequired") return t("errors.fieldRequired", { field: problem.detail });
    return errorText(problem.code, problem.detail);
  }

  async function run(failureKey: string, action: () => Promise<Problem | null>): Promise<void> {
    setIsBusy(true);
    previewHandle?.cancel();
    try {
      const problem = (await prepare()) ?? (await action());
      if (problem) setNotice({ tone: "error", text: t(failureKey, { reason: problemText(problem) }) });
    } catch (error) {
      setNotice({ tone: "error", text: t(failureKey, { reason: problemText(toTtsError(error)) }) });
    } finally {
      setIsBusy(false);
    }
  }

  return {
    selected,
    draft,
    keyInput,
    keyRevision,
    notice,
    isBusy,

    select(provider) {
      previewHandle?.cancel();
      setSelected(provider);
      setDraft(settings.providers[provider]);
      setKeyInput("");
      setNotice(null);
    },

    change(patch) {
      setDraft((current) => ({ ...current, ...patch }));
    },

    setKeyInput,

    preview: () =>
      run("notice.previewFailed", async () => {
        if (selected === MELOTTS_PROVIDER) {
          setNotice({ tone: "ok", text: t("preview.starting") });
          if (!(await whenMelottsStarted())) return { code: "notRunning" };
        }
        setNotice({ tone: "ok", text: t("preview.playing") });
        const handle = speaker.speak(
          buildSpeakRequest({
            text: t("preview.sample"),
            provider: selected,
            config: draft,
            settings,
            fallBackToSystem: false,
          }),
        );
        setPreviewHandle(handle);
        const outcome = await handle.done;
        if (outcome.errorCode) return { code: outcome.errorCode, detail: outcome.errorDetail };
        if (isKeyedProvider(selected)) rememberVoice(selected, draft.voice);
        setNotice(null);
        return null;
      }),

    save: () =>
      run("notice.saveFailed", async () => {
        activateProvider(selected, draft);
        if (isKeyedProvider(selected)) rememberVoice(selected, draft.voice);
        setNotice({ tone: "ok", text: t("notice.saved", { provider: providerName }) });
        return null;
      }),

    async removeKey() {
      if (!isKeyedProvider(selected)) return;
      try {
        await removeStoredKey(selected);
        setNotice({ tone: "ok", text: t("notice.keyRemoved") });
      } catch {
        setNotice({ tone: "error", text: errorText("keychain") });
      }
    },
  };
}
