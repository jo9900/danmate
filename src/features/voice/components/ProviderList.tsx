import { useTranslation } from "react-i18next";
import { Panel } from "../../../components/Panel";
import { useVoiceStore } from "../store";
import { PROVIDER_IDS, isKeyedProvider, type ProviderId } from "../types";
import styles from "./ProviderList.module.css";

interface ProviderListProps {
  selected: ProviderId;
  onSelect: (provider: ProviderId) => void;
}

export function ProviderList({ selected, onSelect }: ProviderListProps) {
  const { t } = useTranslation("voice");
  const activeProvider = useVoiceStore((state) => state.settings.activeProvider);
  const hasKey = useVoiceStore((state) => state.hasKey);

  const statusOf = (provider: ProviderId) => {
    if (!isKeyedProvider(provider)) return t("providers.free");
    return hasKey[provider] ? t("providers.configured") : t("providers.notConfigured");
  };

  return (
    <Panel title={t("providers.title")} className={styles.panel}>
      <ul className={styles.list}>
        {PROVIDER_IDS.map((provider) => {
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
