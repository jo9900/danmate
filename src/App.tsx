import { AppHosts } from "./components/AppHosts";
import { NavRail, type PageId } from "./components/NavRail";
import { useTroubles } from "./hooks/useTroubles";
import { VoiceEngineHost } from "./features/voice";
import { AboutPage } from "./pages/AboutPage";
import { GoLivePage } from "./pages/GoLivePage";
import { OverlayPage } from "./pages/OverlayPage";
import { RoomPage } from "./pages/RoomPage";
import { SettingsPage } from "./pages/SettingsPage";
import { VoicePage } from "./pages/VoicePage";
import { useNavStore } from "./stores/navStore";
import { useSessionStore } from "./stores/sessionStore";
import { isSerious } from "./utils/broadcast";
import styles from "./App.module.css";

const PAGES: Record<PageId, () => React.JSX.Element> = {
  room: RoomPage,
  goLive: GoLivePage,
  voice: VoicePage,
  overlay: OverlayPage,
  about: AboutPage,
  settings: SettingsPage,
};

export default function App() {
  const page = useNavStore((state) => state.page);
  const setPage = useNavStore((state) => state.setPage);
  const isLive = useSessionStore((state) => state.isLive);
  const needsAttention = useTroubles().some(isSerious) && isLive;
  const CurrentPage = PAGES[page];
  return (
    <div className={styles.app}>
      <AppHosts />
      <VoiceEngineHost />
      <NavRail current={page} onSelect={setPage} alertPage={needsAttention ? "goLive" : null} />
      <CurrentPage />
    </div>
  );
}
