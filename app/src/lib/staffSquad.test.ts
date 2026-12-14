import { describe, expect, it } from "vitest";
import type { StaffAreaSummary, StaffSquadView } from "../bindings";
import {
  attentionRoles,
  childAreas,
  defaultSelectedRoleId,
  departmentSummary,
  effectiveRoleStatus,
  expiringStaff,
  formatTopAttrs,
  isExpiringSoon,
  roleCapLabel,
  roleCoverageCounts,
  shortAttrCode,
  staffTargetsAsk,
  topLevelRoles,
} from "./staffSquad";

const makeArea = (overrides: Partial<StaffAreaSummary>): StaffAreaSummary => ({
  id: "scouting",
  label: "Scout",
  group: "Recruitment",
  singleton: false,
  parent_id: null,
  status: "covered",
  count: 4,
  best_score: 15.4,
  best_uid: 1,
  best_name: "Scout A",
  key_attributes: [],
  staff: [],
  ...overrides,
});

describe("staffSquad helpers", () => {
  it("formats short attribute codes and top attribute summaries", () => {
    expect(shortAttrCode("gk_shot_stopping")).toBe("GKS");
    expect(shortAttrCode("judging_player_potential")).toBe("JPP");
    expect(formatTopAttrs([])).toBe("—");
    expect(
      formatTopAttrs([
        { name: "gk_shot_stopping", value: 13 },
        { name: "determination", value: 12 },
        { name: "motivating", value: 11 },
      ]),
    ).toBe("GKS 13 · DET 12 · MOT 11");
  });

  it("detects contracts expiring within 6 months of the game date", () => {
    expect(isExpiringSoon("2026-06-30", "2026-02-01")).toBe(true);
    expect(isExpiringSoon("2026-01-15", "2026-02-01")).toBe(true);
    expect(isExpiringSoon("2027-06-30", "2026-02-01")).toBe(false);
    expect(isExpiringSoon(null, "2026-02-01")).toBe(false);
  });

  it("computes effective status with board caps and child training areas", () => {
    const physio = makeArea({ id: "physio", group: "Medical", count: 9, status: "covered" });
    expect(effectiveRoleStatus(physio, [], 6)).toBe("over");
    expect(effectiveRoleStatus(physio, [], 10)).toBe("covered");
    expect(effectiveRoleStatus(physio, [], null)).toBe("covered");

    const setPieces = makeArea({ id: "set_pieces", group: "Coaching", singleton: true, count: 0, status: "missing" });
    expect(effectiveRoleStatus(setPieces, [], null)).toBe("missing");

    const coaches = makeArea({ id: "coaches", group: "Coaching", count: 7, status: "covered" });
    const gkThin = makeArea({ id: "goalkeeping", group: "Coaching", parent_id: "coaches", count: 1, status: "thin" });
    expect(effectiveRoleStatus(coaches, [gkThin], 13)).toBe("thin");
  });

  it("formats role count/cap labels cleanly", () => {
    expect(roleCapLabel(0, true, null)).toBe("0/1");
    expect(roleCapLabel(1, true, 5)).toBe("1/1");
    expect(roleCapLabel(4, false, 14)).toBe("4/14");
    expect(roleCapLabel(4, false, null)).toBe("4");
  });

  it("summarizes departments and overall role coverage across top-level roles", () => {
    const view: StaffSquadView = {
      club_uid: 1,
      club_name: "Test FC",
      at_pa: false,
      total_staff: 3,
      avg_ca: 140,
      avg_pa: 150,
      total_wage: 20000,
      top_wage: 10000,
      game_date: "2026-07-01",
      areas: [
        makeArea({ id: "coaches", group: "Coaching", count: 2, status: "covered" }),
        makeArea({ id: "attacking", group: "Coaching", parent_id: "coaches", count: 2, status: "covered" }),
        makeArea({ id: "set_pieces", group: "Coaching", singleton: true, count: 0, status: "missing" }),
        makeArea({ id: "scouting", group: "Recruitment", count: 2, status: "covered" }),
      ],
      all_staff: [
        {
          uid: 1,
          name: "A",
          age: 40,
          nation_uid: null,
          job_type: 2,
          preferred_job: 2,
          department: "Coaching",
          best_area_id: "attacking",
          best_area_label: "Attacking",
          ca: 140,
          pa: 150,
          wage: 10000,
          contract_expires: "2028-06-30",
          score: 14.5,
          score_now: 14.5,
          score_at_pa: 15.0,
          top_attrs: [],
        },
      ],
    };

    expect(topLevelRoles(view.areas, "Coaching").map((a) => a.id)).toEqual(["coaches", "set_pieces"]);
    expect(childAreas(view.areas, "coaches").map((a) => a.id)).toEqual(["attacking"]);

    const coaching = departmentSummary(view, "Coaching", {});
    expect(coaching.staffCount).toBe(1);
    expect(coaching.hasAttention).toBe(true);

    const rec = departmentSummary(view, "Recruitment", {});
    expect(rec.hasAttention).toBe(false);

    expect(roleCoverageCounts(view, {})).toEqual({ covered: 2, total: 3 });
  });

  it("orders attention roles by severity, lists expiring staff soonest first, and picks default role", () => {
    const view: StaffSquadView = {
      club_uid: 1,
      club_name: "Test FC",
      at_pa: false,
      total_staff: 4,
      avg_ca: 140,
      avg_pa: 150,
      total_wage: 20000,
      top_wage: 10000,
      game_date: "2026-09-13",
      areas: [
        makeArea({ id: "head_coach", label: "Head Coach", group: "Coaching", singleton: true, count: 1, status: "thin" }),
        makeArea({ id: "coaches", label: "Coaches", group: "Coaching", count: 8, status: "covered" }),
        makeArea({ id: "set_pieces", label: "Set Piece Coach", group: "Coaching", singleton: true, count: 0, status: "missing" }),
        makeArea({ id: "physio", label: "Physio", group: "Medical", count: 5, status: "covered" }),
      ],
      all_staff: [
        {
          uid: 10,
          name: "Later Exp",
          age: 40,
          nation_uid: null,
          job_type: 2,
          preferred_job: 2,
          department: "Coaching",
          best_area_id: "coaches",
          best_area_label: "Coaches",
          ca: 140,
          pa: 150,
          wage: 5000,
          contract_expires: "2027-06-30",
          score: 13.5,
          score_now: 13.5,
          score_at_pa: 14.0,
          top_attrs: [],
        },
        {
          uid: 11,
          name: "Soon Exp",
          age: 45,
          nation_uid: null,
          job_type: 6,
          preferred_job: 6,
          department: "Medical",
          best_area_id: "physio",
          best_area_label: "Physio",
          ca: 135,
          pa: 140,
          wage: 4000,
          contract_expires: "2026-12-31",
          score: 14.2,
          score_now: 14.2,
          score_at_pa: 14.5,
          top_attrs: [],
        },
        {
          uid: 12,
          name: "Long Contract",
          age: 35,
          nation_uid: null,
          job_type: 2,
          preferred_job: 2,
          department: "Coaching",
          best_area_id: "coaches",
          best_area_label: "Coaches",
          ca: 145,
          pa: 155,
          wage: 6000,
          contract_expires: "2029-06-30",
          score: 15.0,
          score_now: 15.0,
          score_at_pa: 15.5,
          top_attrs: [],
        },
      ],
    };

    // With physio cap = 4 (5 > 4 -> over), order should be: missing (set_pieces), over (physio), thin (head_coach)
    const issues = attentionRoles(view, { physio: 4 });
    expect(issues.map((i) => [i.area.id, i.status])).toEqual([
      ["set_pieces", "missing"],
      ["physio", "over"],
      ["head_coach", "thin"],
    ]);

    expect(defaultSelectedRoleId(view, { physio: 4 })).toBe("set_pieces");

    const expiring = expiringStaff(view, 12);
    expect(expiring.map((s) => s.uid)).toEqual([11, 10]);
  });

  it("builds Staff-list role filters and sort for both vacant and covered roles", () => {
    const vacant = makeArea({ id: "technical_director", label: "Technical Director", count: 0, best_score: null });
    const askVacant = staffTargetsAsk(vacant, false, false, true, 50000, 680, false);
    expect(askVacant.filters).toEqual([
      { field: "club_uid", op: "ne", value: 680 },
      { field: "will.technical_director", op: "gte", value: 15 },
      { field: "wage", op: "lte", value: 50000 },
    ]);
    expect(askVacant.columns).toEqual(["job.technical_director"]);
    expect(askVacant.sort).toEqual({ field: "job.technical_director", desc: true });

    const covered = makeArea({ id: "scouting", label: "Scout", count: 5, best_score: 15.93 });
    const askCovered = staffTargetsAsk(covered, true, true, false, null, 680, true);
    expect(askCovered.filters).toEqual([
      { field: "club_uid", op: "ne", value: 680 },
      { field: "job_pa.scouting", op: "gte", value: 15.9 },
      { field: "will.scouting", op: "gte", value: 15 },
      { field: "free_agent", op: "eq", value: true },
    ]);
    expect(askCovered.columns).toEqual(["job_pa.scouting"]);
    expect(askCovered.sort).toEqual({ field: "job_pa.scouting", desc: true });
  });
});
