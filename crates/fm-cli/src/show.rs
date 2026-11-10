//! Output formatting shared by `players` and `staff`.

use fm_scan::{Attribute, Contract, DecodeError, FmDate};

/// Attributes printed per line.
const PER_LINE: usize = 6;

pub fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn date(d: Option<FmDate>) -> String {
    match d {
        Some(d) => d.iso().unwrap_or_else(|| format!("{} day {}", d.year, d.day_of_year)),
        None => "unknown".into(),
    }
}

pub fn nation(name: &Option<String>, code: &Option<String>) -> String {
    match (name, code) {
        (Some(n), Some(c)) => format!("{n} ({c})"),
        (Some(n), None) => n.clone(),
        _ => "unknown".into(),
    }
}

pub fn gender(is_female: bool) -> &'static str {
    if is_female {
        "female"
    } else {
        "male"
    }
}

/// Attributes in a grid: shown value, with the stored byte in brackets.
pub fn attributes(title: &str, attrs: &[Attribute]) {
    println!("     {title} (shown value; stored byte in brackets)");
    for line in attrs.chunks(PER_LINE) {
        let cells: Vec<String> = line
            .iter()
            .map(|a| format!("{:<24}{:>3} [{:>3}]", a.name, a.value, a.raw))
            .collect();
        println!("       {}", cells.join("  "));
    }
}

pub fn contract(contract: Result<Option<Contract>, DecodeError>) {
    let c = match contract {
        Ok(Some(c)) => c,
        Ok(None) => return println!("     contract   none"),
        Err(e) => return println!("     contract   unreadable: {e}"),
    };
    let flags = if c.flags.is_empty() { "none".to_string() } else { c.flags.join(", ") };
    println!(
        "     contract   wage {}/week   expires {}   squad no {}   job type {}   flags: {flags}",
        thousands(c.weekly_wage),
        date(c.expires),
        c.squad_number,
        c.job_type
    );
    let Some(t) = c.team else {
        return println!("     club       (contract has no team)");
    };
    let check = |ok: Option<bool>| match ok {
        Some(true) => "",
        Some(false) => "  NOT THE EXPECTED CLASS",
        None => "  (class not checked)",
    };
    match &t.club {
        Some(club) => println!(
            "     club       {} ({}){}   team type {}   team reputation {}{}",
            club.name.as_deref().unwrap_or("?"),
            club.short_name.as_deref().unwrap_or("?"),
            check(club.class_ok),
            t.team_type.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
            t.reputation.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
            check(t.class_ok)
        ),
        None => println!("     club       (team has no club)"),
    }
    match &t.competition {
        Some(comp) => println!(
            "     division   {} ({})",
            comp.name.as_deref().unwrap_or("?"),
            comp.short_name.as_deref().unwrap_or("?")
        ),
        None => println!("     division   (team has no competition)"),
    }
}
