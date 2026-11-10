// Job names matched to FM's screens by the user. Everything else stays a number: the pairing of the
// other codes is consistent in the data (contract code <-> preferred-job index) but not named by FM yet.
const PREFERRED_JOB: Record<number, string> = { 1: "Assistant Manager", 4: "Scout" };
const CONTRACT_JOB: Record<number, string> = { 20: "Assistant Manager", 14: "Scout" };

export const preferredJobName = (i: number | null | undefined): string | undefined =>
  i == null ? undefined : PREFERRED_JOB[i];
export const contractJobName = (c: number | null | undefined): string | undefined =>
  c == null ? undefined : CONTRACT_JOB[c];
