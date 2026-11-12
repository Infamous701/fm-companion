import { describe, expect, it } from "vitest";
import type { PhotosStatus } from "../bindings";
import { describePhotos } from "./photosStatus";

const status = (over: Partial<PhotosStatus>): PhotosStatus => ({ folder: "C:\\g", source: "automatic", chosen: null, mapped: 716360, ...over });

describe("photos status", () => {
  it("says how many people have a picture, and where the folder came from", () => {
    const v = describePhotos(status({}));
    expect(v.tone).toBe("ok");
    expect(v.headline).toBe("716,360 people have a picture");
    expect(v.detail).toBe("Found automatically");
    expect(v.folder).toBe("C:\\g");
    expect(v.canUseAutomatic).toBe(false);
  });

  it("offers the automatic folder only after one was chosen", () => {
    const v = describePhotos(status({ source: "chosen", chosen: "C:\\g" }));
    expect(v.detail).toBe("Chosen by you");
    expect(v.canUseAutomatic).toBe(true);
  });

  it("says it is reading while the lookup is built", () => {
    const v = describePhotos(status({ mapped: null }));
    expect(v.tone).toBe("busy");
    expect(v.headline).toMatch(/Reading/);
  });

  it("tells the user what to do when no folder is found", () => {
    const v = describePhotos(status({ folder: null, source: "none", mapped: null }));
    expect(v.tone).toBe("warn");
    expect(v.detail).toMatch(/graphics/);
    expect(v.canUseAutomatic).toBe(false);
  });

  it("reports a chosen folder that has gone, and keeps the way back", () => {
    const v = describePhotos(status({ folder: null, source: "none", chosen: "D:\\gone", mapped: null }));
    expect(v.tone).toBe("problem");
    expect(v.detail).toContain("D:\\gone");
    expect(v.canUseAutomatic).toBe(true);
  });

  it("warns when the folder holds no picture packs", () => {
    const v = describePhotos(status({ mapped: 0 }));
    expect(v.tone).toBe("warn");
    expect(v.headline).toMatch(/No picture packs/);
  });
});
