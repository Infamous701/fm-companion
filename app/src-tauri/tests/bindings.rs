//! The UI's types are generated from the Rust types, so the two cannot drift apart.
//!
//!     cargo test -p fm-app --test bindings                      # fails if app/src/bindings.ts is stale
//!     UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings    # rewrites it
//!
//! 64-bit integers are exported as `number`: ts-rs would say `bigint`, but every value that reaches
//! the UI fits in 53 bits and travels as a JSON number.

use fm_app_lib::{AppSummary, Diagnostics, FinishKind, LayoutStatus, PhotosSource, PhotosStatus, PictureKind, ScanFinished, ScanStatus, UpdateInfo, UpdateProgress};
use fm_store::*;
use ts_rs::{Config, TS};

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.ts");

fn generate() -> String {
    let cfg = Config::default();
    let decls = [
        // the command results
        AppSummary::decl(&cfg),
        Diagnostics::decl(&cfg),
        UpdateInfo::decl(&cfg),
        UpdateProgress::decl(&cfg),
        LayoutStatus::decl(&cfg),
        ScanStatus::decl(&cfg),
        ScanFinished::decl(&cfg),
        FinishKind::decl(&cfg),
        PhotosSource::decl(&cfg),
        PhotosStatus::decl(&cfg),
        PictureKind::decl(&cfg),
        PersonHit::decl(&cfg),
        PlaceHit::decl(&cfg),
        DbSummary::decl(&cfg),
        ScanInfo::decl(&cfg),
        SaveRenameMatch::decl(&cfg),
        SaveOverview::decl(&cfg),
        // queries and lists
        Subject::decl(&cfg),
        Suggested::decl(&cfg),
        Op::decl(&cfg),
        Value::decl(&cfg),
        Filter::decl(&cfg),
        Sort::decl(&cfg),
        Query::decl(&cfg),
        <Page<PlayerRow>>::decl(&cfg),
        PlayerRow::decl(&cfg),
        StaffRow::decl(&cfg),
        ClubRow::decl(&cfg),
        FieldKind::decl(&cfg),
        FieldDef::decl(&cfg),
        // profiles
        PersonView::decl(&cfg),
        ContractView::decl(&cfg),
        NamedValue::decl(&cfg),
        HistoryPoint::decl(&cfg),
        AttributeChange::decl(&cfg),
        InjuryView::decl(&cfg),
        SeasonLine::decl(&cfg),
        PlayerProfile::decl(&cfg),
        LeagueOption::decl(&cfg),
        LeagueMetric::decl(&cfg),
        RadarAxis::decl(&cfg),
        VsLeagueRoleOption::decl(&cfg),
        LadderEntry::decl(&cfg),
        PlayerVsLeague::decl(&cfg),
        SimilarPlayersQuery::decl(&cfg),
        SimilarPlayer::decl(&cfg),
        AtPa::decl(&cfg),
        PeakForecast::decl(&cfg),
        ProjectedValue::decl(&cfg),
        RoleRating::decl(&cfg),
        PositionRoles::decl(&cfg),
        BestRole::decl(&cfg),
        PlayerRoles::decl(&cfg),
        RoleScore::decl(&cfg),
        // the squad
        Cover::decl(&cfg),
        SquadMode::decl(&cfg),
        SquadSelection::decl(&cfg),
        DepthEntry::decl(&cfg),
        SlotPick::decl(&cfg),
        SquadView::decl(&cfg),
        BackLineFilter::decl(&cfg),
        PinnedPlayer::decl(&cfg),
        SquadAnalysisOptions::decl(&cfg),
        SquadPlayerOption::decl(&cfg),
        ConcernSeverity::decl(&cfg),
        ConcernCategory::decl(&cfg),
        PillarStatus::decl(&cfg),
        FormationSlot::decl(&cfg),
        FormationFit::decl(&cfg),
        ConcernPlayerRef::decl(&cfg),
        SquadConcern::decl(&cfg),
        PlayerConcernItem::decl(&cfg),
        PlayerConcerns::decl(&cfg),
        AttributePillar::decl(&cfg),
        ProfileBucket::decl(&cfg),
        AttrAvg::decl(&cfg),
        ValuedPlayer::decl(&cfg),
        SquadGrowth::decl(&cfg),
        SquadFinances::decl(&cfg),
        SquadComposition::decl(&cfg),
        LeagueBenchmark::decl(&cfg),
        SquadProfile::decl(&cfg),
        SquadAnalysisView::decl(&cfg),
        AreaAvailability::decl(&cfg),
        OverviewPlayer::decl(&cfg),
        SquadOverview::decl(&cfg),
        DevelopmentRange::decl(&cfg),
        AttrDelta::decl(&cfg),
        SquadMoverRow::decl(&cfg),
        SquadDevelopmentView::decl(&cfg),
        Performer::decl(&cfg),
        TopPerformers::decl(&cfg),
        TacticInfo::decl(&cfg),
        OtherPosition::decl(&cfg),
        OptionOrder::decl(&cfg),
        OptionFilters::decl(&cfg),
        OptionsPage::decl(&cfg),
        OptionsQuery::decl(&cfg),
        OptionRow::decl(&cfg),
        StaffAreaStatus::decl(&cfg),
        ClubStaffMember::decl(&cfg),
        ClubStaffOverviewRow::decl(&cfg),
        StaffAreaSummary::decl(&cfg),
        StaffSquadView::decl(&cfg),
        StaffOptionOrder::decl(&cfg),
        StaffOptionFilters::decl(&cfg),
        StaffOptionsQuery::decl(&cfg),
        StaffOptionRow::decl(&cfg),
        StaffJobPreference::decl(&cfg),
        StaffJobRating::decl(&cfg),
        StaffProfile::decl(&cfg),
        ClubProfile::decl(&cfg),
        NationalTeamView::decl(&cfg),
        NationalSquadPlace::decl(&cfg),
        NationalProfile::decl(&cfg),
        NationalJobPlace::decl(&cfg),
        NationalJob::decl(&cfg),
        NationalPlace::decl(&cfg),
        TeamView::decl(&cfg),
        SquadPlace::decl(&cfg),
        LoanPlace::decl(&cfg),
        // the user's own data
        Shortlist::decl(&cfg),
        PersonLists::decl(&cfg),
        ShortlistEntry::decl(&cfg),
        PresetDef::decl(&cfg),
        Preset::decl(&cfg),
    ];
    let mut out = String::from(
        "// Generated by `cargo test -p fm-app --test bindings` (UPDATE_BINDINGS=1 rewrites it). Do not edit.\n\
         // The Rust types are the source of truth.\n\n",
    );
    for d in decls {
        out.push_str("export ");
        out.push_str(&d.replace("bigint", "number"));
        out.push_str("\n\n");
    }
    out.trim_end().to_string() + "\n"
}

#[test]
fn bindings_are_up_to_date() {
    let want = generate();
    if std::env::var("UPDATE_BINDINGS").is_ok() {
        std::fs::write(FILE, &want).unwrap();
        return;
    }
    let have = std::fs::read_to_string(FILE).unwrap_or_default().replace("\r\n", "\n");
    assert!(
        have == want,
        "app/src/bindings.ts is out of date with the Rust types; run: UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings"
    );
}

#[test]
fn every_generic_page_is_a_page_of_something() {
    // Page<T> is exported once, generic: the UI instantiates it per list.
    let g = generate();
    assert!(g.contains("export type Page<T> = "), "{g}");
    assert!(!g.contains("bigint"));
}
