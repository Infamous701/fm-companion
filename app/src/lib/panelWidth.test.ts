import { describe, expect, it } from "vitest";
import { clampPanelWidth, defaultPanelWidth, isWidthOrNull, MAX_PANEL, MIN_PANEL, panelWidth } from "./panelWidth";

describe("panel width", () => {
  it("starts wider on a bigger window", () => {
    expect(defaultPanelWidth(900)).toBe(340);
    expect(defaultPanelWidth(1280)).toBe(340);
    expect(defaultPanelWidth(1920)).toBe(384);
    expect(defaultPanelWidth(2560)).toBe(460);
    expect(defaultPanelWidth(5120)).toBe(460);
  });

  it("keeps a dragged width between the limits", () => {
    expect(clampPanelWidth(100, 1920)).toBe(MIN_PANEL);
    expect(clampPanelWidth(420, 1920)).toBe(420);
    expect(clampPanelWidth(900, 2560)).toBe(MAX_PANEL);
    expect(clampPanelWidth(419.6, 1920)).toBe(420);
  });

  it("leaves the results at least 40% of a small window", () => {
    expect(clampPanelWidth(560, 1100)).toBe(560); // 60% of 1100 is 660: allowed
    expect(clampPanelWidth(560, 800)).toBe(480); // 60% of 800
    expect(clampPanelWidth(560, 400)).toBe(MIN_PANEL); // never below the minimum
  });

  it("uses the remembered width, or the default for this window", () => {
    expect(panelWidth(null, 1920)).toBe(384);
    expect(panelWidth(450, 1920)).toBe(450);
    expect(panelWidth(450, 1000)).toBe(450); // 60% of 1000 is 600
    expect(panelWidth(540, 800)).toBe(480); // a width chosen on a big screen fits a small one
  });

  it("recognise a stored width", () => {
    expect(isWidthOrNull(null)).toBe(true);
    expect(isWidthOrNull(420)).toBe(true);
    expect(isWidthOrNull(0)).toBe(false);
    expect(isWidthOrNull("420")).toBe(false);
    expect(isWidthOrNull(Number.NaN)).toBe(false);
  });
});
