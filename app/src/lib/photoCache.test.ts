import { describe, expect, it, vi } from "vitest";
import { createPhotoCache } from "./photoCache";

describe("photo cache", () => {
  it("reads a found photo once", async () => {
    const load = vi.fn(async () => "data:image/png;base64,AAAA");
    const cache = createPhotoCache(load);
    expect(await cache.get(1)).toBe("data:image/png;base64,AAAA");
    expect(await cache.get(1)).toBe("data:image/png;base64,AAAA");
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("asks again for someone with no photo", async () => {
    const load = vi.fn(async () => null);
    const cache = createPhotoCache(load);
    expect(await cache.get(2)).toBeNull();
    expect(await cache.get(2)).toBeNull();
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("shares one read between two calls made together", async () => {
    let release: (v: string) => void = () => {};
    const load = vi.fn(() => new Promise<string>((r) => (release = r)));
    const cache = createPhotoCache(load);
    const a = cache.get(3);
    const b = cache.get(3);
    release("data:x");
    expect(await a).toBe("data:x");
    expect(await b).toBe("data:x");
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("drops the least recently used photo past the limit", async () => {
    const load = vi.fn(async (uid: number) => `data:${uid}`);
    const cache = createPhotoCache(load, 2);
    await cache.get(1);
    await cache.get(2);
    await cache.get(1); // 1 is now newer than 2
    await cache.get(3); // drops 2
    load.mockClear();
    await cache.get(1);
    await cache.get(3);
    expect(load).not.toHaveBeenCalled();
    await cache.get(2);
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("forgets everything when cleared", async () => {
    const load = vi.fn(async () => "data:ok");
    const cache = createPhotoCache(load);
    await cache.get(5);
    cache.clear();
    await cache.get(5);
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("does not cache a failed read", async () => {
    const load = vi.fn().mockRejectedValueOnce(new Error("boom")).mockResolvedValueOnce("data:ok");
    const cache = createPhotoCache(load);
    await expect(cache.get(4)).rejects.toThrow("boom");
    expect(await cache.get(4)).toBe("data:ok");
  });
});
