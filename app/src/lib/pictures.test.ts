import { describe, expect, it } from "vitest";
import { picturePath } from "./pictures";

describe("picture addresses", () => {
  it("names the group the packs use, then the game's ID", () => {
    expect(picturePath("club", 676)).toBe("club/676");
    expect(picturePath("competition", 11)).toBe("comp/11");
    expect(picturePath("nation", 765)).toBe("nation/765");
    expect(picturePath("person", 7458500)).toBe("person/7458500");
  });
});
