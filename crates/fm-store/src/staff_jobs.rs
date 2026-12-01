//! Staff job suitability ratings: how well a staff member's attributes fit each FM27 job.
//!
//! Each job is scored as a weighted average of its key and preferable attributes on the 1-20 scale,
//! rounded to one decimal place. Weights align with `crate::staff_squad` so a staff member's
//! profile scores match their club-staffing scores on the Squad -> Staff screen.

use std::collections::HashMap;

use serde::Serialize;

/// One staff job's suitability rating, with the attributes it is made of (for highlighting).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StaffJobRating {
    pub id: String,
    pub name: String,
    /// Department: `"Coaching"`, `"Recruitment"`, or `"Medical"`.
    pub department: String,
    /// Weighted average of the job's attributes on the 1-20 scale, rounded to 1 decimal.
    pub score: f64,
    /// Whether this job matches the staff member's `preferred_job` index.
    pub is_preferred: bool,
    /// Primary attributes (highlighted as key in the Attributes card).
    pub key: Vec<String>,
    /// Supporting attributes (highlighted as preferable in the Attributes card).
    pub preferable: Vec<String>,
}

struct StaffJobDef {
    id: &'static str,
    name: &'static str,
    department: &'static str,
    preferred_job: i64,
    key: &'static [(&'static str, f64)],
    preferable: &'static [(&'static str, f64)],
}

const STAFF_JOBS: &[StaffJobDef] = &[
    // --- Coaching ---
    StaffJobDef {
        id: "head_coach",
        name: "Head Coach",
        department: "Coaching",
        preferred_job: 0,
        key: &[
            ("coaching_tactical", 2.5),
            ("people_management", 2.0),
            ("motivating", 2.0),
        ],
        preferable: &[
            ("determination", 1.5),
            ("tactical_knowledge", 1.5),
        ],
    },
    StaffJobDef {
        id: "assistant_manager",
        name: "Assistant Manager",
        department: "Coaching",
        preferred_job: 1,
        key: &[
            ("tactical_knowledge", 2.5),
            ("people_management", 2.0),
            ("motivating", 2.0),
            ("judging_player_ability", 1.5),
        ],
        preferable: &[
            ("judging_player_potential", 1.0),
            ("determination", 1.0),
            ("coaching_tactical", 1.0),
        ],
    },
    StaffJobDef {
        id: "coach",
        name: "Coach",
        department: "Coaching",
        preferred_job: 2,
        key: &[
            ("coaching_tactical", 2.0),
            ("coaching_technical", 2.0),
            ("coaching_attacking", 1.5),
            ("coaching_defending", 1.5),
        ],
        preferable: &[
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffJobDef {
        id: "youth_dev",
        name: "Head of Youth Development",
        department: "Coaching",
        preferred_job: 10,
        key: &[
            ("working_with_youngsters", 2.5),
            ("judging_player_potential", 2.0),
            ("judging_player_ability", 1.5),
        ],
        preferable: &[
            ("people_management", 1.0),
            ("motivating", 1.0),
        ],
    },
    StaffJobDef {
        id: "goalkeeping",
        name: "Goalkeeper Coach",
        department: "Coaching",
        preferred_job: 5,
        key: &[("gk_shot_stopping", 3.0)],
        preferable: &[
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffJobDef {
        id: "fitness",
        name: "Fitness Coach",
        department: "Coaching",
        preferred_job: 6,
        key: &[("coaching_fitness", 3.0)],
        preferable: &[
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffJobDef {
        id: "set_pieces",
        name: "Set Piece Coach",
        department: "Coaching",
        preferred_job: 7,
        key: &[
            ("coaching_set_pieces", 3.0),
            ("coaching_tactical", 1.5),
        ],
        preferable: &[
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffJobDef {
        id: "analysis",
        name: "Performance Analyst",
        department: "Coaching",
        preferred_job: 12,
        key: &[
            ("analysing_data", 3.0),
            ("tactical_knowledge", 2.0),
        ],
        preferable: &[
            ("judging_player_ability", 1.0),
            ("judging_player_potential", 1.0),
        ],
    },
    // --- Recruitment ---
    StaffJobDef {
        id: "general_manager",
        name: "General Manager",
        department: "Recruitment",
        preferred_job: 9,
        key: &[
            ("negotiating", 2.5),
            ("judging_player_ability", 2.0),
            ("judging_player_potential", 2.0),
        ],
        preferable: &[
            ("judging_staff_ability", 1.5),
            ("people_management", 1.0),
        ],
    },
    StaffJobDef {
        id: "technical_director",
        name: "Technical Director",
        department: "Recruitment",
        preferred_job: 14,
        key: &[
            ("judging_staff_ability", 3.0),
            ("negotiating", 2.0),
        ],
        preferable: &[
            ("judging_player_ability", 1.5),
            ("judging_player_potential", 1.5),
            ("people_management", 1.0),
        ],
    },
    StaffJobDef {
        id: "scouting",
        name: "Scout",
        department: "Recruitment",
        preferred_job: 4,
        key: &[
            ("judging_player_ability", 2.5),
            ("judging_player_potential", 2.5),
        ],
        preferable: &[
            ("analysing_data", 1.0),
            ("tactical_knowledge", 1.0),
        ],
    },
    StaffJobDef {
        id: "rec_analysis",
        name: "Recruitment Analyst",
        department: "Recruitment",
        preferred_job: 12,
        key: &[
            ("analysing_data", 3.0),
            ("judging_player_potential", 2.0),
            ("judging_player_ability", 1.5),
        ],
        preferable: &[("tactical_knowledge", 1.0)],
    },
    StaffJobDef {
        id: "loan_manager",
        name: "Loan Manager",
        department: "Recruitment",
        preferred_job: 11,
        key: &[
            ("judging_player_potential", 2.5),
            ("judging_player_ability", 2.0),
            ("negotiating", 1.5),
        ],
        preferable: &[("people_management", 1.5)],
    },
    // --- Medical ---
    StaffJobDef {
        id: "physio",
        name: "Physio",
        department: "Medical",
        preferred_job: 3,
        key: &[("physiotherapy", 3.0)],
        preferable: &[
            ("determination", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffJobDef {
        id: "sports_science",
        name: "Sports Scientist",
        department: "Medical",
        preferred_job: 13,
        key: &[("sports_science", 3.0)],
        preferable: &[
            ("determination", 1.0),
            ("people_management", 1.0),
        ],
    },
];

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Every staff job `(id, name, preferred_job_index)` in definition order.
pub fn all_jobs() -> Vec<(&'static str, &'static str, i64)> {
    STAFF_JOBS.iter().map(|j| (j.id, j.name, j.preferred_job)).collect()
}

/// Returns `(name, preferred_job_index)` for a known `job_id`.
pub fn job_info(id: &str) -> Option<(&'static str, i64)> {
    STAFF_JOBS.iter().find(|j| j.id == id).map(|j| (j.name, j.preferred_job))
}

/// Rates every staff job now and (when `preferred_job` is known and `pa > ca`) at PA.
pub fn rate_with_pa(
    attributes: &HashMap<String, f64>,
    preferred_job: Option<i64>,
    age_years: Option<f64>,
    ca: i64,
    pa: i64,
) -> Vec<(StaffJobRating, Option<f64>)> {
    let now = rate(attributes, preferred_job);
    let pa_scores: HashMap<String, f64> = if let (Some(j), true) = (preferred_job, pa > ca) {
        if let Some(proj) = crate::staff_potential::project(j, age_years.unwrap_or(40.0), ca, pa, attributes) {
            let mut projected_map = attributes.clone();
            for p in proj {
                projected_map.insert(p.name, p.value as f64);
            }
            rate(&projected_map, preferred_job)
                .into_iter()
                .map(|r| (r.id, r.score))
                .collect()
        } else {
            HashMap::new()
        }
    } else {
        HashMap::new()
    };
    now.into_iter()
        .map(|r| {
            let s_pa = pa_scores.get(&r.id).copied();
            (r, s_pa)
        })
        .collect()
}

/// Rates every staff job from a staff member's attributes (1-20), best score first.
///
/// A job is skipped when any of its key attributes are missing. Equal scores break ties in favour
/// of `preferred_job`, then definition order.
pub fn rate(attributes: &HashMap<String, f64>, preferred_job: Option<i64>) -> Vec<StaffJobRating> {
    if attributes.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<StaffJobRating> = Vec::with_capacity(STAFF_JOBS.len());
    for job in STAFF_JOBS {
        let has_keys = job.key.iter().all(|(name, _)| attributes.contains_key(*name));
        if !has_keys {
            continue;
        }
        let mut num = 0.0;
        let mut den = 0.0;
        for &(name, weight) in job.key.iter().chain(job.preferable.iter()) {
            if let Some(&v) = attributes.get(name) {
                num += v * weight;
                den += weight;
            }
        }
        if den <= 0.0 {
            continue;
        }
        out.push(StaffJobRating {
            id: job.id.to_string(),
            name: job.name.to_string(),
            department: job.department.to_string(),
            score: round2(num / den),
            is_preferred: preferred_job == Some(job.preferred_job),
            key: job.key.iter().map(|(n, _)| (*n).to_string()).collect(),
            preferable: job.preferable.iter().map(|(n, _)| (*n).to_string()).collect(),
        });
    }
    out.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.is_preferred.cmp(&a.is_preferred))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(pairs: &[(&str, f64)]) -> HashMap<String, f64> {
        pairs.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
    }

    #[test]
    fn empty_attributes_gives_no_jobs() {
        assert!(rate(&HashMap::new(), Some(0)).is_empty());
    }

    #[test]
    fn ranks_specialist_highest_and_marks_preferred() {
        let a = attrs(&[
            ("working_with_youngsters", 17.0),
            ("judging_player_ability", 18.0),
            ("judging_player_potential", 18.0),
            ("people_management", 15.0),
            ("motivating", 15.0),
            ("determination", 16.0),
            ("negotiating", 14.0),
            ("judging_staff_ability", 14.0),
            ("coaching_attacking", 13.0),
            ("coaching_defending", 10.0),
            ("coaching_tactical", 11.0),
            ("coaching_technical", 13.0),
            ("coaching_fitness", 10.0),
            ("coaching_set_pieces", 9.0),
            ("gk_shot_stopping", 2.0),
            ("tactical_knowledge", 11.0),
            ("analysing_data", 8.0),
            ("physiotherapy", 1.0),
            ("sports_science", 1.0),
        ]);
        let jobs = rate(&a, Some(10));
        assert_eq!(jobs.len(), STAFF_JOBS.len());
        assert_eq!(jobs[0].id, "youth_dev");
        assert!(jobs[0].is_preferred);
        assert_eq!(
            jobs[0].key,
            vec!["working_with_youngsters", "judging_player_potential", "judging_player_ability"]
        );
        // Physio and Sports Scientist should be at the bottom.
        let bottom: Vec<&str> = jobs.iter().rev().take(3).map(|j| j.id.as_str()).collect();
        assert!(bottom.contains(&"physio"));
        assert!(bottom.contains(&"sports_science"));
        assert!(bottom.contains(&"goalkeeping"));
    }

    #[test]
    fn ties_prefer_preferred_job() {
        let a = attrs(&[
            ("physiotherapy", 18.0),
            ("sports_science", 18.0),
            ("determination", 14.0),
            ("people_management", 14.0),
        ]);
        let jobs = rate(&a, Some(13));
        assert_eq!(jobs[0].id, "sports_science");
        assert!(jobs[0].is_preferred);
        assert_eq!(jobs[1].id, "physio");
        assert_eq!(jobs[0].score, jobs[1].score);
    }

    #[test]
    fn skips_jobs_missing_all_key_attributes() {
        let a = attrs(&[("physiotherapy", 16.0), ("determination", 12.0), ("people_management", 12.0)]);
        let jobs = rate(&a, Some(3));
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].id, "physio");
        assert_eq!(jobs[0].score, 14.4);
    }
}
