import styles from "./Slider.module.css";

interface SliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  /** Text shown next to the label, such as `70%`. */
  valueText: string;
  onChange: (value: number) => void;
}

export function Slider({ label, value, min, max, valueText, onChange }: SliderProps) {
  return (
    <label className={styles.slider}>
      <span className={styles.head}>
        <span>{label}</span>
        <span className={styles.value}>{valueText}</span>
      </span>
      <input
        type="range"
        className={styles.range}
        min={min}
        max={max}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
      />
    </label>
  );
}
