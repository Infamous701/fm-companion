import { describe, expect, it } from "vitest";
import { focusTrapTarget } from "./useFocusTrap";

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
