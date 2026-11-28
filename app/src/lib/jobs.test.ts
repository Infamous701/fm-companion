import { describe, expect, it } from "vitest";
import { contractJobName, preferredJobName, showContractJob, staffJobLabel, JOB_OPTIONS, jobOfFilter, jobsOfFilter, jobsToFilter, jobOptionGroup } from "./jobs";

describe("contract job type", () => {
  it("is hidden on a player, whose type is always 1", () => {
    expect(showContractJob("player", 1)).toBe(false);
    expect(showContractJob("player_staff", 1)).toBe(false);
  });

  it("is shown for staff, whatever the code", () => {
    expect(showContractJob("staff", 14)).toBe(true);
    expect(showContractJob("staff", 1)).toBe(true);
  });

  it("is shown for a player-and-staff person with a staff code", () => {
    expect(showContractJob("player_staff", 17)).toBe(true);
  });

  it("is hidden when there is no value", () => {
    expect(showContractJob("staff", null)).toBe(false);
    expect(showContractJob("player", undefined)).toBe(false);
  });

  it("still names the codes matched against the game", () => {
    expect(contractJobName(14)).toBe("Scout");
    expect(contractJobName(20)).toBe("Assistant Manager");
    expect(contractJobName(1)).toBeUndefined();
  });
});

describe("the job in a staff list", () => {
  it("is the job on the contract, by FM's name", () => {
    expect(staffJobLabel(14)).toBe("Scout");
    expect(staffJobLabel(20)).toBe("Assistant Manager");
    expect(staffJobLabel(26)).toBe("Fitness Coach");
  });
  it("is Coach for Willy Caballero's contract (2), not his preferred job", () => {
    expect(staffJobLabel(2)).toBe("Coach");
  });
  it("is Technical Director for João Portilha's contract (88)", () => {
    expect(staffJobLabel(88)).toBe("Technical Director");
  });
  it("names the codes matched in FM", () => {
    expect(staffJobLabel(16)).toBe("Head Coach");
    expect(staffJobLabel(44)).toBe("Chief Scout");
    expect(staffJobLabel(46)).toBe("Doctor");
    expect(staffJobLabel(38)).toBe("Chief Doctor");
    expect(staffJobLabel(66)).toBe("Owner");
    expect(staffJobLabel(4)).toBe("Chairperson");
  });
  it("names every preferred job from 0 to 14", () => {
    for (let i = 0; i <= 14; i++) expect(preferredJobName(i), `index ${i}`).toBeTruthy();
    expect(preferredJobName(0)).toBe("Head Coach");
    expect(preferredJobName(14)).toBe("Technical Director");
    expect(preferredJobName(15)).toBeUndefined();
  });
  it("falls back to the code when no name is known, and to nothing without a contract", () => {
    expect(staffJobLabel(55)).toBe("Job type 55");
    expect(staffJobLabel(null)).toBe("");
    expect(staffJobLabel(undefined)).toBe("");
  });
});

describe("job filter options", () => {
  it("list each job name once, alphabetically, with every code that has it", () => {
    const contract = JOB_OPTIONS.job_type;
    const names = contract.map((o) => o.name);
    expect(new Set(names).size).toBe(names.length);
    expect([...names].sort((a, b) => a.localeCompare(b))).toEqual(names);
    expect(contract.find((o) => o.name === "Physio")?.codes).toEqual([12, 50]);
    expect(contract.find((o) => o.name === "Head Coach")?.codes).toEqual([16]);
    expect(JOB_OPTIONS.preferred_job.find((o) => o.name === "Scout")?.codes).toEqual([4]);
  });

  it("know which job a filter value is", () => {
    expect(jobOfFilter("job_type", 16)?.name).toBe("Head Coach");
    expect(jobOfFilter("job_type", [50, 12])?.name).toBe("Physio");
    expect(jobOfFilter("job_type", [12])).toBeNull(); // not all of Physio's codes
    expect(jobOfFilter("preferred_job", 99)).toBeNull();
  });

  it("combine and round-trip multiple selected jobs", () => {
    const filter = jobsToFilter("job_type", new Set(["Head Coach", "Physio"]));
    expect(filter).toEqual({ field: "job_type", op: "in", value: [12, 16, 50] });
    expect(jobsOfFilter("job_type", filter!.value)).toEqual(new Set(["Head Coach", "Physio"]));
    expect(jobsToFilter("job_type", new Set(["Head Coach"]))).toEqual({ field: "job_type", op: "eq", value: 16 });
    expect(jobsToFilter("job_type", new Set())).toBeNull();
  });

  it("assigns every job option to a group", () => {
    for (const o of [...JOB_OPTIONS.job_type, ...JOB_OPTIONS.preferred_job]) {
      expect(jobOptionGroup(o.name), o.name).toBeDefined();
    }
  });
});
