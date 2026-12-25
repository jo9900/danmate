import { useTranslation } from "react-i18next";
import { Panel } from "../../../components/Panel";
import { canUseMelotts, useMelottsStore } from "../melottsStore";
import { useVoiceStore } from "../store";
import { MELOTTS_PROVIDER, PROVIDER_IDS, isKeyedProvider, type ProviderId } from "../types";
import styles from "./ProviderList.module.css";

interface ProviderListProps {
  selected: ProviderId;
  onSelect: (provider: ProviderId) => void;
}

export function ProviderList({ selected, onSelect }: ProviderListProps) {
  const { t } = useTranslation("voice");
  const activeProvider = useVoiceStore((state) => state.settings.activeProvider);
  const hasKey = useVoiceStore((state) => state.hasKey);

  const melotts = useMelottsStore((state) => state.status);
  // Some builds come without the local voice.
  const isMelottsShown = melotts.state !== "unavailable" || activeProvider === MELOTTS_PROVIDER;
  const shownProviders = PROVIDER_IDS.filter((provider) => provider !== MELOTTS_PROVIDER || isMelottsShown);

  const statusOf = (provider: ProviderId) => {
    if (provider === MELOTTS_PROVIDER && !canUseMelotts(melotts)) return t("providers.notDownloaded");
    if (!isKeyedProvider(provider)) return t("providers.free");
    return hasKey[provider] ? t("providers.configured") : t("providers.notConfigured");
  };

  return (
    <Panel title={t("providers.title")} className={styles.panel}>
      <ul className={styles.list}>
        {shownProviders.map((provider) => {
          const isSelected = provider === selected;
          return (
            <li key={provider}>
              <button
                type="button"
                className={isSelected ? `${styles.item} ${styles.selected}` : styles.item}
                aria-current={isSelected ? "true" : undefined}
                onClick={() => onSelect(provider)}
              >
                <span className={styles.text}>
                  <span className={styles.name}>{t(`providers.${provider}.name`)}</span>
                  <span className={styles.status}>{statusOf(provider)}</span>
                </span>
                {provider === activeProvider && <span className={styles.inUse}>{t("providers.inUse")}</span>}
              </button>
            </li>
          );
        })}
      </ul>
      <p className={styles.note}>{t("providers.fallbackNote")}</p>
    </Panel>
  );
}
