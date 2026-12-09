import { describe, expect, it } from "vitest";
import { REPO, SOURCE_URL, feedbackUrl } from "../src/lib/links";

describe("feedbackUrl", () => {
  it("points the bug link at the code repo's bug form", () => {
    expect(feedbackUrl("bug")).toBe(
      "https://github.com/Infamous701/fm-companion/issues/new?template=bug_report.yml",
    );
  });
  it("points the feature link at the feature form", () => {
    expect(feedbackUrl("feature")).toBe(
      "https://github.com/Infamous701/fm-companion/issues/new?template=feature_request.yml",
    );
  });
  it("names the public code repo, not the retired feedback repo", () => {
    expect(REPO).toBe("Infamous701/fm-companion");
    expect(SOURCE_URL).toBe("https://github.com/Infamous701/fm-companion");
  });
});
