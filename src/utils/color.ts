type Color = [number, number, number];

export const toHexColor = (color: Color) => `#${color.map((part) => part.toString(16).padStart(2, "0")).join("")}`;

/** From `#rrggbb`, as a colour field gives it. */
export function fromHexColor(text: string): Color {
  const value = Number.parseInt(text.slice(1), 16);
  return [(value >> 16) & 255, (value >> 8) & 255, value & 255];
}
