import { describe, expect, it } from "vitest";
import { FEEDBACK_REPO, feedbackUrl } from "../src/lib/links";

describe("feedbackUrl", () => {
  it("points the bug link at the public feedback repo's bug form", () => {
    expect(feedbackUrl("bug")).toBe(
      "https://github.com/Infamous701/fm-companion-feedback/issues/new?template=bug_report.yml",
    );
  });
  it("points the feature link at the feature form", () => {
    expect(feedbackUrl("feature")).toBe(
      "https://github.com/Infamous701/fm-companion-feedback/issues/new?template=feature_request.yml",
    );
  });
  it("never names the private code repo", () => {
    expect(FEEDBACK_REPO).toBe("Infamous701/fm-companion-feedback");
  });
});
