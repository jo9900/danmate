import { useSessionStore } from "../stores/sessionStore";
import { LiveConsole } from "./goLive/LiveConsole";
import { LoginStep } from "./goLive/LoginStep";

export function GoLivePage() {
  const isLoggedIn = useSessionStore((state) => state.login.loggedIn);
  return isLoggedIn ? <LiveConsole /> : <LoginStep />;
}
