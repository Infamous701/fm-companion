import { describe, expect, it } from "vitest";
import { formatDate, formatDuration, formatMonthYear, formatNumber, formatScanTime, formatSize } from "./format";

describe("format", () => {
  it("groups thousands", () => {
    expect(formatNumber(0)).toBe("0");
    expect(formatNumber(218123)).toBe("218,123");
    expect(formatNumber(1234567.6)).toBe("1,234,568");
  });

  it("formats ISO dates and leaves anything else alone", () => {
    expect(formatDate("2030-06-21")).toBe("21 Jun 2030");
    expect(formatMonthYear("2030-06-21")).toBe("Jun 2030");
    expect(formatMonthYear(null)).toBe("unknown");
    expect(formatMonthYear("soon")).toBe("soon");
    expect(formatDate("2026-01-05")).toBe("5 Jan 2026");
    expect(formatDate(null)).toBe("unknown");
    expect(formatDate(undefined)).toBe("unknown");
    expect(formatDate("soon")).toBe("soon");
    expect(formatDate("2026-13-01")).toBe("2026-13-01");
  });

  it("formats the scan time as UTC", () => {
    expect(formatScanTime("2026-11-10 08:01:33")).toBe("10 Nov 2026, 08:01 UTC");
    expect(formatScanTime("whenever")).toBe("whenever");
  });

  it("formats durations and sizes", () => {
    expect(formatDuration(null)).toBe("unknown");
    expect(formatDuration(52_400)).toBe("52 s");
    expect(formatDuration(64_000)).toBe("1 min 4 s");
    expect(formatSize(666.4)).toBe("666 MB");
    expect(formatSize(1536)).toBe("1.5 GB");
  });
});
