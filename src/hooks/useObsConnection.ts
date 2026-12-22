import { useCallback, useEffect, useState } from "react";
import { toCommandError, type CommandError } from "../services/commandError";
import { connectObs, disconnectObs, OBS_PASSWORD_ACCOUNT, type ObsStatus } from "../services/obs";
import { hasSecret, setSecret } from "../services/secrets";
import { useSessionStore } from "../stores/sessionStore";
import { DEFAULT_OBS_HOST, DEFAULT_OBS_PORT, SETTING_KEYS } from "../stores/settingKeys";
import { useSetting } from "./useSetting";

interface UseObsConnectionResult {
  status: ObsStatus;
  host: string;
  setHost: (host: string) => void;
  port: number;
  setPort: (port: number) => void;
  /** Typed but not yet saved; cleared as soon as it is stored in the keychain. */
  password: string;
  setPassword: (password: string) => void;
  hasSavedPassword: boolean;
  isConnecting: boolean;
  error: CommandError | null;
  connect: () => Promise<boolean>;
  disconnect: () => void;
}

export function useObsConnection(): UseObsConnectionResult {
  const status = useSessionStore((state) => state.obs);
  const [host, setHost] = useSetting(SETTING_KEYS.obsHost, DEFAULT_OBS_HOST);
  const [port, setPort] = useSetting(SETTING_KEYS.obsPort, DEFAULT_OBS_PORT);
  const [, setAutoConnect] = useSetting(SETTING_KEYS.obsAutoConnect, false);
  const [password, setPassword] = useState("");
  const [hasSavedPassword, setHasSavedPassword] = useState(false);
  const [isConnecting, setIsConnecting] = useState(false);
  const [error, setError] = useState<CommandError | null>(null);

  useEffect(() => {
    hasSecret(OBS_PASSWORD_ACCOUNT)
      .then(setHasSavedPassword)
      .catch(() => undefined);
  }, []);

  const connect = useCallback(async () => {
    setError(null);
    setIsConnecting(true);
    try {
      if (password.length > 0) {
        await setSecret(OBS_PASSWORD_ACCOUNT, password);
        setPassword("");
        setHasSavedPassword(true);
      }
      useSessionStore.getState().setObs(await connectObs(host.trim(), port));
      setAutoConnect(true);
      return true;
    } catch (reason) {
      setError(toCommandError(reason));
      return false;
    } finally {
      setIsConnecting(false);
    }
  }, [password, host, port, setAutoConnect]);

  const disconnect = useCallback(() => {
    setAutoConnect(false);
    void disconnectObs()
      .catch(() => undefined)
      .then(() => useSessionStore.getState().refreshObs());
  }, [setAutoConnect]);

  return {
    status,
    host,
    setHost,
    port,
    setPort,
    password,
    setPassword,
    hasSavedPassword,
    isConnecting,
    error,
    connect,
    disconnect,
  };
}
