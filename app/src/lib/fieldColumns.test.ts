import { describe, expect, it } from "vitest";
import type { FieldDef } from "../bindings";
import { defaultWidthOf, extraKeys, headingOf, isRated, showValue } from "./fieldColumns";

const def = (key: string, label: string, kind: FieldDef["kind"] = "number"): FieldDef => ({ key, label, group: "G", kind });

describe("rated fields", () => {
  it("are attributes, positions and personality", () => {
    expect(isRated("attr.pace")).toBe(true);
    expect(isRated("pos.ST")).toBe(true);
    expect(isRated("personality.ambition")).toBe(true);
    expect(isRated("role.Poacher")).toBe(true);
    expect(isRated("role_pa.Poacher")).toBe(true);
    expect(isRated("home_reputation")).toBe(false);
  });
  it("are coloured by the 1-20 bands, position ratings and personality as attributes are", () => {
    expect(showValue(def("attr.pace", "pace"), 18).band).toBe("v5");
    expect(showValue(def("pos.ST", "ST"), 15).band).toBe("v4");
    expect(showValue(def("pos.DC", "DC"), 10).band).toBe("v2");
    expect(showValue(def("personality.ambition", "ambition"), 5).band).toBe("v1");
  });
  it("mark only a 20 for the pill (18 and 19 have the colour alone), and only on rated fields", () => {
    expect(showValue(def("attr.pace", "pace"), 20).top).toBe(true);
    expect(showValue(def("pos.ST", "ST"), 20).top).toBe(true);
    expect(showValue(def("attr.pace", "pace"), 19).top).toBe(false);
    expect(showValue(def("height", "Height"), 20).top).toBe(false);
  });
});

describe("season stats", () => {
  it("show an average match rating with two decimals, banded as match ratings", () => {
    expect(showValue(def("last_rating", "Rating last season"), 7.05)).toMatchObject({ text: "7.05", band: "v4" });
    expect(showValue(def("season_rating", "Rating this season"), 6.5)).toMatchObject({ text: "6.50", band: "v2" });
    expect(showValue(def("last_goals", "Goals last season"), 25)).toMatchObject({ text: "25", band: null });
  });
});

describe("headings", () => {
  it("are Title Case, except for positions", () => {
    expect(headingOf(def("attr.off_the_ball", "off the ball"))).toBe("Off the Ball");
    expect(headingOf(def("pos.ST", "ST"))).toBe("ST");
    expect(headingOf(def("personality.ambition", "ambition (hidden)"))).toBe("Ambition (hidden)");
  });
});

describe("cells", () => {
  it("show a rating with its colour", () => {
    expect(showValue(def("attr.pace", "pace"), 19)).toEqual({ text: "19", band: "v5", top: false, flag: null });
    expect(showValue(def("role.Poacher", "Poacher"), 19.24)).toEqual({ text: "19.24", band: "v5", top: false, flag: null });
    expect(showValue(def("role.Poacher", "Poacher"), 15.6)).toEqual({ text: "15.6", band: "v4", top: false, flag: null });
    expect(showValue(def("role.Poacher", "Poacher"), 20)).toEqual({ text: "20", band: "v5", top: true, flag: null });
    expect(showValue(def("job.Scout", "Scout"), 15.6)).toEqual({ text: "15.6", band: "v4", top: false, flag: null });
    expect(showValue(def("best_job_score", "Best job score"), 16.45)).toEqual({ text: "16.45", band: "v4", top: false, flag: null });
  });
  it("show numbers with separators and no colour", () => {
    expect(showValue(def("world_reputation", "World reputation"), 9277)).toEqual({ text: "9,277", band: null, top: false, flag: null });
  });
  it("show yes and no", () => {
    expect(showValue(def("transfer_listed", "x", "bool"), true).text).toBe("Yes");
    expect(showValue(def("transfer_listed", "x", "bool"), false).text).toBe("No");
    expect(showValue(def("transfer_listed", "x", "bool"), true).flag).toBe("yes");
    expect(showValue(def("transfer_listed", "x", "bool"), false).flag).toBe("no");
    expect(showValue(def("height", "Height"), 180)).toEqual({ text: `5' 11"`, band: null, top: false, flag: null });
    expect(showValue(def("height", "Height"), 188)).toEqual({ text: `6' 2"`, band: null, top: false, flag: null });
  });
  it("show dates the usual way and text as it is", () => {
    expect(showValue(def("expires", "x", "date"), "2031-06-30").text).toBe("30 Jun 2031");
    expect(showValue(def("listing", "x", "text"), "loan").text).toBe("loan");
  });
  it("are empty when the value is missing", () => {
    expect(showValue(def("attr.pace", "pace"), undefined)).toEqual({ text: "", band: null, top: false, flag: null });
  });
});

describe("widths", () => {
  it("suit the kind of field", () => {
    // an attribute is headed with its short name, so it is narrow; one with no short name needs the room
    expect(defaultWidthOf(def("attr.pace", "pace"))).toBeLessThan(defaultWidthOf(def("attr.not_an_attribute", "x")));
    expect(defaultWidthOf(def("pos.ST", "ST"))).toBeLessThan(defaultWidthOf(def("personality.ambition", "ambition")));
    expect(defaultWidthOf(def("height", "Height", "number"))).toBeGreaterThan(0);
  });
});

describe("extra keys", () => {
  it("are the shown keys that are not built in, once each", () => {
    expect(extraKeys(["name", "attr.pace", "ca", "attr.pace", "pos.ST"], new Set(["name", "ca"]))).toEqual(["attr.pace", "pos.ST"]);
  });
});
