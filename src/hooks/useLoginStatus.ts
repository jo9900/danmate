import { useCallback, useEffect, useState } from "react";
import { getLoginStatus, logout, type LoginStatus } from "../services/login";

const LOGGED_OUT: LoginStatus = { loggedIn: false, uid: null };

interface UseLoginStatusResult {
  status: LoginStatus;
  refresh: () => Promise<void>;
  signOut: () => Promise<void>;
}

export function useLoginStatus(): UseLoginStatusResult {
  const [status, setStatus] = useState<LoginStatus>(LOGGED_OUT);

  const refresh = useCallback(async () => {
    try {
      setStatus(await getLoginStatus());
    } catch {
      setStatus(LOGGED_OUT);
    }
  }, []);

  const signOut = useCallback(async () => {
    await logout();
    setStatus(LOGGED_OUT);
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  return { status, refresh, signOut };
}
