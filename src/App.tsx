import { useState } from "react";
import { NavRail, type PageId } from "./components/NavRail";
import { AboutPage } from "./pages/AboutPage";
import { GoLivePage } from "./pages/GoLivePage";
import { OverlayPage } from "./pages/OverlayPage";
import { RoomPage } from "./pages/RoomPage";
import { SettingsPage } from "./pages/SettingsPage";
import { VoicePage } from "./pages/VoicePage";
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
  const [page, setPage] = useState<PageId>("room");
  const CurrentPage = PAGES[page];
  return (
    <div className={styles.app}>
      <NavRail current={page} onSelect={setPage} />
      <CurrentPage />
    </div>
  );
}
