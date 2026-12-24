import logo from "../assets/logo.png";
import styles from "./AppLogo.module.css";

interface AppLogoProps {
  size: "small" | "large";
}

export function AppLogo({ size }: AppLogoProps) {
  return <img src={logo} className={styles[size]} alt="" draggable={false} />;
}
