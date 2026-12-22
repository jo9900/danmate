import { describe, expect, it } from "vitest";
import { buildWidgetConfig, DEFAULT_WIDGET_PREFS } from "./widgetConfig";

describe("buildWidgetConfig", () => {
  it("combines the saved choices, the language and the goal", () => {
    const goal = { label: "Followers", current: 4812, target: 5000 };
    expect(buildWidgetConfig(DEFAULT_WIDGET_PREFS, "zh-TW", goal)).toEqual({
      language: "zh-TW",
      opacity: 70,
      fontSize: 16,
      showChat: true,
      showAlerts: true,
      showSuperChat: true,
      showGoal: true,
      showFollow: false,
      showEnter: true,
      goal,
    });
  });

  it("keeps opacity and font size inside their ranges", () => {
    const config = buildWidgetConfig({ ...DEFAULT_WIDGET_PREFS, opacity: 140, fontSize: 3.2 }, "zh-CN", null);
    expect(config.opacity).toBe(100);
    expect(config.fontSize).toBe(12);
  });

  it("sends no goal when there is no target", () => {
    const config = buildWidgetConfig(DEFAULT_WIDGET_PREFS, "zh-CN", { label: "x", current: 5, target: 0 });
    expect(config.goal).toBeNull();
  });
});
