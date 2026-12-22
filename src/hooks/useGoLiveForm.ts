import { useCallback, useMemo, useState } from "react";
import { useVoiceSummary, voiceActions } from "../features/voice";
import { toCommandError, updateLiveTitle } from "../services/bilibili";
import { runStartLive } from "../stores/goLiveFlow";
import { useSessionStore } from "../stores/sessionStore";
import { SETTING_KEYS } from "../stores/settingKeys";
import { rememberArea, type AreaChoice } from "../utils/areas";
import { useSetting } from "./useSetting";
import { useTransientValue } from "./useTransientValue";

const NO_RECENT_AREAS: AreaChoice[] = [];
const TITLE_SAVED_MS = 2500;

export type StartBlocker = "noTitle" | "noArea";

export interface GoLiveForm {
  title: string;
  setTitle: (title: string) => void;
  area: AreaChoice | null;
  chooseArea: (area: AreaChoice) => void;
  recentAreas: AreaChoice[];
  connectChat: boolean;
  setConnectChat: (isOn: boolean) => void;
  openOverlay: boolean;
  setOpenOverlay: (isOn: boolean) => void;
  startVoice: boolean;
  setStartVoice: (isOn: boolean) => void;
  /** Why the stream cannot be started yet; null when it can. */
  blocker: StartBlocker | null;
  isBusy: boolean;
  isTitleSaved: boolean;
  start: () => void;
  saveTitle: () => void;
}

/** Title, area and options of the go-live form, remembered between runs, plus its two actions. */
export function useGoLiveForm(): GoLiveForm {
  const room = useSessionStore((state) => state.room);
  const [savedTitle, setTitle] = useSetting<string | null>(SETTING_KEYS.goLiveTitle, null);
  const [savedArea, chooseArea] = useSetting<AreaChoice | null>(SETTING_KEYS.goLiveArea, null);
  const [recentAreas, setRecentAreas] = useSetting(SETTING_KEYS.recentAreas, NO_RECENT_AREAS);
  const [connectChat, setConnectChat] = useSetting(SETTING_KEYS.connectChat, true);
  const [openOverlay, setOpenOverlay] = useSetting(SETTING_KEYS.openOverlay, false);
  const [startVoice, setStartVoice] = useSetting(SETTING_KEYS.startVoice, false);
  const [autoPush] = useSetting(SETTING_KEYS.obsAutoPush, true);
  const { isPaused } = useVoiceSummary();
  const [isBusy, setIsBusy] = useState(false);
  const [titleSaved, showTitleSaved] = useTransientValue<true>(TITLE_SAVED_MS);

  const title = savedTitle ?? room?.title ?? "";
  const roomArea = useMemo<AreaChoice | null>(() => {
    if (!room || room.areaId <= 0) return null;
    return { id: room.areaId, name: room.areaName, parentId: room.parentAreaId, parentName: room.parentAreaName };
  }, [room]);
  const area = savedArea ?? roomArea;
  const trimmedTitle = title.trim();
  const blocker: StartBlocker | null = trimmedTitle.length === 0 ? "noTitle" : area === null ? "noArea" : null;

  const start = useCallback(() => {
    if (area === null || trimmedTitle.length === 0) return;
    const session = useSessionStore.getState();
    setIsBusy(true);
    void runStartLive({
      area,
      title: trimmedTitle,
      connectChat,
      openOverlay,
      pushToObs: autoPush && session.obs.connected,
    })
      .then((isStarted) => {
        if (!isStarted) return;
        setRecentAreas(rememberArea(recentAreas, area));
        if (startVoice && isPaused) voiceActions.togglePause();
      })
      .finally(() => setIsBusy(false));
  }, [area, trimmedTitle, connectChat, openOverlay, autoPush, recentAreas, setRecentAreas, startVoice, isPaused]);

  const saveTitle = useCallback(() => {
    if (trimmedTitle.length === 0) return;
    const session = useSessionStore.getState();
    session.setFlowResult(null, []);
    setIsBusy(true);
    updateLiveTitle(trimmedTitle)
      .then(() => {
        showTitleSaved(true);
        return session.refreshRoom();
      })
      .catch((reason: unknown) => {
        const error = toCommandError(reason);
        session.setFlowResult(error, []);
        if (error.code === "loginExpired") session.markLoginExpired();
      })
      .finally(() => setIsBusy(false));
  }, [trimmedTitle, showTitleSaved]);

  return {
    title,
    setTitle,
    area,
    chooseArea,
    recentAreas,
    connectChat,
    setConnectChat,
    openOverlay,
    setOpenOverlay,
    startVoice,
    setStartVoice,
    blocker,
    isBusy,
    isTitleSaved: titleSaved === true,
    start,
    saveTitle,
  };
}
