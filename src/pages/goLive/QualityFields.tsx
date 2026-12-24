import { useTranslation } from "react-i18next";
import { SegmentedControl } from "../../components/SegmentedControl";
import { Slider } from "../../components/Slider";
import { useQuality } from "../../hooks/useBroadcastChoices";
import { BITRATE_RANGE_KBPS, suggestQuality, type FrameRate, type Resolution } from "../../utils/broadcast";
import styles from "./QualityFields.module.css";

const RESOLUTIONS: readonly { value: Resolution; label: string }[] = [
  { value: "1080p", label: "1080p" },
  { value: "720p", label: "720p" },
];
const KBPS_PER_MBPS = 1000;

interface QualityFieldsProps {
  isDisabled: boolean;
}

/** Size, frame rate and bitrate. Fixed while live. */
export function QualityFields({ isDisabled }: QualityFieldsProps) {
  const { t } = useTranslation("broadcast");
  const [quality, setQuality] = useQuality();
  const rates: { value: FrameRate; label: string }[] = [
    { value: "60", label: t("quality.fps", { value: 60 }) },
    { value: "30", label: t("quality.fps", { value: 30 }) },
  ];
  return (
    <fieldset className={styles.fields} disabled={isDisabled}>
      <legend className={styles.legend}>{t("quality.title")}</legend>
      <div className={styles.choices}>
        <SegmentedControl
          label={t("quality.resolution")}
          options={RESOLUTIONS}
          value={quality.resolution}
          onChange={(resolution) => setQuality(suggestQuality(resolution, quality.fps))}
        />
        <SegmentedControl
          label={t("quality.frameRate")}
          options={rates}
          value={quality.fps}
          onChange={(fps) => setQuality(suggestQuality(quality.resolution, fps))}
        />
      </div>
      <Slider
        label={t("quality.bitrate")}
        valueText={t("quality.mbps", { value: quality.videoKbps / KBPS_PER_MBPS })}
        value={quality.videoKbps / BITRATE_RANGE_KBPS.step}
        min={BITRATE_RANGE_KBPS.min / BITRATE_RANGE_KBPS.step}
        max={BITRATE_RANGE_KBPS.max / BITRATE_RANGE_KBPS.step}
        onChange={(steps) => setQuality({ ...quality, videoKbps: steps * BITRATE_RANGE_KBPS.step })}
      />
      <p className={styles.hint}>{t(isDisabled ? "quality.fixed" : "quality.hint")}</p>
    </fieldset>
  );
}
