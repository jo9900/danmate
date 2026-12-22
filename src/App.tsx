import { AppHosts } from "./components/AppHosts";
import { NavRail, type PageId } from "./components/NavRail";
import { VoiceEngineHost } from "./features/voice";
import { AboutPage } from "./pages/AboutPage";
import { GoLivePage } from "./pages/GoLivePage";
import { OverlayPage } from "./pages/OverlayPage";
import { RoomPage } from "./pages/RoomPage";
import { SettingsPage } from "./pages/SettingsPage";
import { VoicePage } from "./pages/VoicePage";
import { useNavStore } from "./stores/navStore";
import styles from "./App.module.css";

const PAGES: Record<PageId, () => React.JSX.Element> = {
  room: RoomPage,
  goLive: GoLivePage,
  voice: VoicePage,
  overlay: OverlayPage,
  sponsor: AboutPage,
  settings: SettingsPage,
};

export default function App() {
  const page = useNavStore((state) => state.page);
  const setPage = useNavStore((state) => state.setPage);
  const CurrentPage = PAGES[page];
  return (
    <div className={styles.app}>
      <AppHosts />
      <VoiceEngineHost />
      <NavRail current={page} onSelect={setPage} />
      <CurrentPage />
    </div>
  );
}
