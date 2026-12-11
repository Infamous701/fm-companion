import { describe, expect, it } from "vitest";
import type { StaffJobRating } from "../bindings";
import {
  filterJobsByMode,
  jobMarksFor,
  jobScoreNow,
  jobsFor,
  jobWillingness,
  pickedJob,
  TOP_JOBS,
  topJobs,
  willingnessMap,
} from "./staffJobs";

const job = (id: string, name: string, score: number, extra: Partial<StaffJobRating> = {}): StaffJobRating => ({
  id,
  name,
  department: "Coaching",
  score,
  is_preferred: false,
  key: ["working_with_youngsters"],
  preferable: ["people_management"],
  ...extra,
});

describe("staffJobs", () => {
  it("picks today's or projected jobs based on atPa", () => {
    const now = [job("youth_dev", "Head of Youth Development", 15.2)];
    const pa = [job("youth_dev", "Head of Youth Development", 16.4)];
    expect(jobsFor({ jobs: now, jobs_at_pa: pa }, false)).toBe(now);
    expect(jobsFor({ jobs: now, jobs_at_pa: pa }, true)).toBe(pa);
    expect(jobsFor({ jobs: now, jobs_at_pa: [] }, true)).toBe(now);
  });

  it("limits to TOP_JOBS by default", () => {
    const list = Array.from({ length: 8 }, (_, i) => job(`j${i}`, `Job ${i}`, 18 - i));
    expect(topJobs(list)).toHaveLength(TOP_JOBS);
    expect(topJobs(list, 3).map((j) => j.id)).toEqual(["j0", "j1", "j2"]);
  });

  it("defaults to the top job, clears on null, and falls back to top if a picked id is not shown", () => {
    const list = [
      job("youth_dev", "Head of Youth Development", 15.2),
      job("scouting", "Scout", 14.1),
    ];
    expect(pickedJob(list, undefined)?.id).toBe("youth_dev");
    expect(pickedJob(list, "scouting")?.id).toBe("scouting");
    expect(pickedJob(list, "physio")?.id).toBe("youth_dev");
    expect(pickedJob(list, null)).toBeUndefined();
    expect(pickedJob([], undefined)).toBeUndefined();
  });

  it("looks up today's score by job id", () => {
    const now = [job("youth_dev", "Head of Youth Development", 15.2), job("scouting", "Scout", 14.1)];
    expect(jobScoreNow(now, "scouting")).toBe(14.1);
    expect(jobScoreNow(now, "physio")).toBeUndefined();
    expect(jobScoreNow(null, "scouting")).toBeUndefined();
  });

  it("maps key and preferable attributes to marks", () => {
    const j = job("youth_dev", "Head of Youth Development", 15.2, {
      key: ["working_with_youngsters", "judging_player_potential"],
      preferable: ["people_management", "motivating"],
    });
    const m = jobMarksFor(j);
    expect(m.get("working_with_youngsters")).toBe("key");
    expect(m.get("judging_player_potential")).toBe("key");
    expect(m.get("people_management")).toBe("preferable");
    expect(m.get("motivating")).toBe("preferable");
    expect(jobMarksFor(undefined).size).toBe(0);
  });

  it("filters by willingness >= 10 in willing mode and falls back if none qualify", () => {
    const list = [
      job("set_pieces", "Set Piece Coach", 14.9),
      job("fitness", "Fitness Coach", 10.7),
      job("coach", "Coach", 11.2),
    ];
    const prefs = willingnessMap([
      { job_index: 7, rating: 20 },
      { job_index: 2, rating: 10 },
      { job_index: 6, rating: 1 },
    ]);
    expect(jobWillingness(list[0], prefs)).toBe(20);
    expect(filterJobsByMode(list, prefs, "willing").map((j) => j.id)).toEqual(["set_pieces", "coach"]);
    expect(filterJobsByMode(list, prefs, "all").map((j) => j.id)).toEqual(["set_pieces", "fitness", "coach"]);

    // Falls back to all when no job meets WILLING_MIN
    const low = willingnessMap([{ job_index: 7, rating: 5 }]);
    expect(filterJobsByMode(list, low, "willing").map((j) => j.id)).toEqual(["set_pieces", "fitness", "coach"]);
  });
});
