const ICON_PATHS = {
  room: ["M4 5h16v11H9l-5 4z"],
  goLive: ["M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z", "M6 6a8.5 8.5 0 0 0 0 12", "M18 6a8.5 8.5 0 0 1 0 12"],
  voice: ["M4 10v4h4l5 4V6l-5 4z", "M17 9a4 4 0 0 1 0 6"],
  overlay: ["M12 4l8 4-8 4-8-4z", "M4 12l8 4 8-4", "M4 16l8 4 8-4"],
  about: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z", "M12 11v6", "M12 7.2v.6"],
  settings: [
    "M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
    "M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M5.6 18.4l2.1-2.1M16.3 7.7l2.1-2.1",
  ],
  copy: ["M9 9h10v10H9z", "M5 15V5h10"],
  eye: ["M2.5 12s3.5-6 9.5-6 9.5 6 9.5 6-3.5 6-9.5 6-9.5-6-9.5-6z", "M12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z"],
  eyeOff: ["M4 4l16 16", "M9.5 6.4A9.6 9.6 0 0 1 12 6c6 0 9.5 6 9.5 6a16 16 0 0 1-3 3.6", "M6 8.2A15.5 15.5 0 0 0 2.5 12s3.5 6 9.5 6a9.7 9.7 0 0 0 4-.9"],
  lock: ["M6 11h12v9H6z", "M8.5 11V8a3.5 3.5 0 0 1 7 0v3"],
  unlock: ["M6 11h12v9H6z", "M8.5 11V8a3.5 3.5 0 0 1 6.7-1.4"],
  up: ["M12 19V6", "M6.5 11.5L12 6l5.5 5.5"],
  down: ["M12 5v13", "M6.5 12.5L12 18l5.5-5.5"],
  trash: ["M5 7h14", "M9 7V4.500h6V7", "M7 7l1 12.500h8L17 7"],
  undo: ["M8.5 5L4.5 9l4 4", "M4.5 9H14a5.5 5.5 0 0 1 0 11h-3"],
  redo: ["M15.5 5l4 4-4 4", "M19.5 9H10a5.5 5.5 0 0 0 0 11h3"],
  capture: ["M3.5 5h17v11h-17z", "M9 20h6"],
  image: ["M4 5h16v14H4z", "M4 16l4.5-4.5 4 4 3-3L20 17", "M15.5 8.500v.1"],
  text: ["M5 7V5h14v2", "M12 5v14", "M9.5 19h5"],
  chat: ["M4 5h16v11H9l-5 4z"],
  alerts: ["M5 10h14v10H5z", "M4 7h16v3H4z", "M12 7v13", "M12 7S8.5 3 7.5 5.5 12 7 12 7s3.5-4 4.5-1.500S12 7 12 7z"],
  goal: ["M3.5 10h17v4h-17z", "M4 12h9"],
} as const;

export type IconName = keyof typeof ICON_PATHS;

interface IconProps {
  name: IconName;
  size?: number;
}

export function Icon({ name, size = 20 }: IconProps) {
  return (
    <svg
      aria-hidden="true"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {ICON_PATHS[name].map((d) => (
        <path key={d} d={d} />
      ))}
    </svg>
  );
}
