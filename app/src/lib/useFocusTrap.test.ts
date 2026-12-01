import { describe, expect, it } from "vitest";
import {
  focusTrapTarget,
  hasBlockingModal,
  hasOpenModalLayer,
  isTopModalLayer,
  popModalLayer,
  pushModalLayer,
} from "./useFocusTrap";

describe("focusTrapTarget", () => {
  const container = "dialog";
  const nodes = ["first", "middle", "last"];

  it("keeps focus on the container when there are no focusable descendants", () => {
    expect(focusTrapTarget(container, [], container, true, false)).toBe(container);
    expect(focusTrapTarget(container, [], container, true, true)).toBe(container);
  });

  it("wraps Tab from the last focusable element to the first", () => {
    expect(focusTrapTarget(container, nodes, "last", true, false)).toBe("first");
  });

  it("wraps Shift+Tab from the first focusable element to the last", () => {
    expect(focusTrapTarget(container, nodes, "first", true, true)).toBe("last");
  });

  it("lets the browser handle Tab between interior elements", () => {
    expect(focusTrapTarget(container, nodes, "first", true, false)).toBeNull();
    expect(focusTrapTarget(container, nodes, "middle", true, false)).toBeNull();
    expect(focusTrapTarget(container, nodes, "middle", true, true)).toBeNull();
    expect(focusTrapTarget(container, nodes, "last", true, true)).toBeNull();
  });

  it("pulls focus back inside when focus has escaped the container", () => {
    expect(focusTrapTarget(container, nodes, "outside", false, false)).toBe("first");
    expect(focusTrapTarget(container, nodes, "outside", false, true)).toBe("last");
  });
});

describe("modal layer stack", () => {
  it("tracks the topmost layer across stacked drawers and modals", () => {
    const drawer = Symbol("drawer");
    const settings = Symbol("modal");
    expect(hasOpenModalLayer()).toBe(false);
    expect(hasBlockingModal()).toBe(false);

    pushModalLayer(drawer, "drawer");
    expect(hasOpenModalLayer()).toBe(true);
    expect(hasBlockingModal()).toBe(false);
    expect(isTopModalLayer(drawer)).toBe(true);

    // Settings opens over the Drawer: Settings becomes topmost and blocking
    pushModalLayer(settings, "modal");
    expect(isTopModalLayer(drawer)).toBe(false);
    expect(isTopModalLayer(settings)).toBe(true);
    expect(hasBlockingModal()).toBe(true);

    // Closing Settings returns ownership cleanly to the underlying Drawer
    popModalLayer(settings);
    expect(isTopModalLayer(drawer)).toBe(true);
    expect(hasOpenModalLayer()).toBe(true);
    expect(hasBlockingModal()).toBe(false);

    popModalLayer(drawer);
    expect(hasOpenModalLayer()).toBe(false);
    expect(isTopModalLayer(drawer)).toBe(false);
  });

  it("handles out-of-order dismissal cleanly", () => {
    const bottom = Symbol("bottom");
    const top = Symbol("top");
    pushModalLayer(bottom, "drawer");
    pushModalLayer(top, "drawer");
    popModalLayer(bottom);
    expect(isTopModalLayer(top)).toBe(true);
    expect(hasOpenModalLayer()).toBe(true);
    popModalLayer(top);
    expect(hasOpenModalLayer()).toBe(false);
  });
});
