// Exact layout-matched shimmer skeletons for every Squad tab, reusing the real grid classes
// (`.ov-grid`, `.ov-fin-body`, `.ov-inj-body`, `.sa-top-grid`, `.sa-bottom-grid`, `.staff-minimal`, `.squad-body`).

import { skeletonWidth } from "../lib/skeleton";
import type { SquadTab } from "./SquadHeader";

/** Compact table-like shimmer rows (avatar + name + trailing numeric columns). */
export function SkeletonLines({ rows = 6, cols = 3, avatar = true }: { rows?: number; cols?: number; avatar?: boolean }) {
  return (
    <div className="sq-skel-list" aria-hidden="true">
      {Array.from({ length: rows }, (_, r) => (
        <div key={r} className="sq-skel-row">
          {avatar && <span className="skeleton sq-skel-avatar" />}
          <span className="skeleton sq-skel-main" style={{ width: `${skeletonWidth(r, 0)}%` }} />
          {cols >= 2 && <span className="skeleton sq-skel-num" style={{ width: `${34 + ((r * 17) % 24)}px` }} />}
          {cols >= 3 && <span className="skeleton sq-skel-num" style={{ width: `${42 + ((r * 23) % 26)}px` }} />}
        </div>
      ))}
    </div>
  );
}

/** Pitch-shaped shimmer placeholder + IN/OUT swap rows for Overview Best XI. */
export function OverviewPitchSkeleton() {
  return (
    <div className="sq-skel-pitch-wrap" aria-label="Finding your best XI…">
      <div className="skeleton sq-skel-pitch" />
      <SkeletonLines rows={4} cols={2} />
    </div>
  );
}

/** 2-column skeleton matching Overview's Finances & Contracts card (`.ov-fin-body`). */
export function OverviewFinancesSkeleton() {
  return (
    <div className="ov-fin-body sq-skel-fin" aria-hidden="true">
      <div className="sq-skel-fin-left">
        <div className="sq-skel-stat-grid">
          {[0, 1, 2, 3].map((i) => (
            <div key={i} className="sq-skel-stat-box">
              <span className="skeleton" style={{ width: "68%", height: "0.7rem" }} />
              <span className="skeleton" style={{ width: "52%", height: "1.15rem" }} />
            </div>
          ))}
        </div>
        <span className="skeleton" style={{ width: "100%", height: "8px", borderRadius: "99px" }} />
        <SkeletonLines rows={4} cols={2} avatar={false} />
      </div>
      <div className="sq-skel-fin-right">
        <SkeletonLines rows={6} cols={3} />
      </div>
    </div>
  );
}

/** 2-column skeleton matching Overview's Injuries card (`.ov-inj-body`). */
export function OverviewInjuriesSkeleton() {
  return (
    <div className="ov-inj-body" aria-hidden="true">
      <div className="ov-inj-left sq-skel-fin-left">
        <div className="sq-skel-stat-grid">
          {[0, 1, 2, 3].map((i) => (
            <div key={i} className="sq-skel-stat-box">
              <span className="skeleton" style={{ width: "60%", height: "0.7rem" }} />
              <span className="skeleton" style={{ width: "42%", height: "1.15rem" }} />
            </div>
          ))}
        </div>
        <SkeletonLines rows={4} cols={2} avatar={false} />
      </div>
      <div className="sq-skel-fin-right">
        <SkeletonLines rows={7} cols={2} />
      </div>
    </div>
  );
}

/** Full Squad screen skeleton matching the active tab while the initial `squad` command loads. */
export function SquadScreenSkeleton({ tab = "overview" }: { tab?: SquadTab }) {
  return (
    <div className="squad-screen" aria-busy="true" aria-label="Reading your squad…">
      <div className="card squad-head sq-skel-head">
        <div className="sq-skel-head-top">
          <span className="skeleton sq-skel-crest" />
          <div className="sq-skel-head-lines">
            <span className="skeleton" style={{ width: "180px", height: "1.35rem" }} />
            <span className="skeleton" style={{ width: "280px", height: "0.85rem" }} />
          </div>
          <div className="sq-skel-metrics">
            <span className="skeleton" style={{ width: "74px", height: "2rem" }} />
            <span className="skeleton" style={{ width: "92px", height: "2rem" }} />
            <span className="skeleton" style={{ width: "86px", height: "2rem" }} />
            <span className="skeleton" style={{ width: "110px", height: "2rem" }} />
          </div>
        </div>
        <div className="sq-skel-tabs">
          <span className="skeleton" style={{ width: "68px", height: "1.5rem" }} />
          <span className="skeleton" style={{ width: "60px", height: "1.5rem" }} />
          <span className="skeleton" style={{ width: "68px", height: "1.5rem" }} />
          <span className="skeleton" style={{ width: "52px", height: "1.5rem" }} />
        </div>
      </div>

      {tab === "analysis" ? (
        <SquadAnalysisSkeleton />
      ) : tab === "staff" ? (
        <StaffSquadSkeleton />
      ) : tab === "players" ? (
        <div className="squad-body squad-body-wide" aria-hidden="true">
          <section className="card sq-skel-card">
            <div className="skeleton sq-skel-pitch" style={{ height: "480px" }} />
          </section>
          <section className="card sq-skel-card">
            <span className="skeleton" style={{ width: "130px", height: "1rem" }} />
            <SkeletonLines rows={10} cols={3} />
          </section>
          <section className="card sq-skel-card">
            <span className="skeleton" style={{ width: "150px", height: "1rem" }} />
            <SkeletonLines rows={10} cols={3} />
          </section>
        </div>
      ) : (
        <div className="ov-grid">
          <section className="card ov-card ov-xi">
            <div className="ov-head">
              <span className="skeleton" style={{ width: "92px", height: "1rem" }} />
            </div>
            <OverviewPitchSkeleton />
          </section>
          <section className="card ov-card ov-fin">
            <div className="ov-head">
              <span className="skeleton" style={{ width: "150px", height: "1rem" }} />
            </div>
            <OverviewFinancesSkeleton />
          </section>
          <section className="card ov-card ov-inj">
            <div className="ov-head">
              <span className="skeleton" style={{ width: "84px", height: "1rem" }} />
            </div>
            <OverviewInjuriesSkeleton />
          </section>
          <section className="card ov-card ov-yth">
            <div className="ov-head">
              <span className="skeleton" style={{ width: "96px", height: "1rem" }} />
            </div>
            <SkeletonLines rows={8} cols={3} />
          </section>
          <section className="card ov-card ov-top">
            <div className="ov-head">
              <span className="skeleton" style={{ width: "118px", height: "1rem" }} />
            </div>
            <SkeletonLines rows={6} cols={2} />
          </section>
        </div>
      )}
    </div>
  );
}

/** Exact layout skeleton for Squad -> Analysis (`.sa-view` with `.sa-top-grid` + `.sa-bottom-grid`). */
export function SquadAnalysisSkeleton() {
  return (
    <div className="sa-view" aria-busy="true" aria-label="Analyzing your squad…">
      <div className="sa-top-grid">
        <section className="card sq-skel-card">
          <div className="sq-skel-bar">
            <span className="skeleton" style={{ width: "140px", height: "1.05rem" }} />
            <span className="skeleton" style={{ width: "220px", height: "1.4rem" }} />
          </div>
          <SkeletonLines rows={9} cols={3} avatar={false} />
        </section>
        <section className="card sq-skel-card">
          <div className="sq-skel-bar">
            <span className="skeleton" style={{ width: "150px", height: "1.05rem" }} />
            <span className="skeleton" style={{ width: "80px", height: "0.95rem" }} />
          </div>
          <div className="skeleton sq-skel-pitch" style={{ height: "420px" }} />
        </section>
      </div>
      <div className="sa-bottom-grid">
        <section className="card sq-skel-card">
          <span className="skeleton" style={{ width: "130px", height: "1.05rem" }} />
          <SkeletonLines rows={5} cols={2} avatar={false} />
        </section>
        <section className="card sq-skel-card">
          <span className="skeleton" style={{ width: "150px", height: "1.05rem" }} />
          <SkeletonLines rows={6} cols={2} />
        </section>
        <section className="card sq-skel-card">
          <span className="skeleton" style={{ width: "115px", height: "1.05rem" }} />
          <div className="sq-skel-stat-grid">
            {[0, 1, 2, 3].map((i) => (
              <div key={i} className="sq-skel-stat-box">
                <span className="skeleton" style={{ width: "65%", height: "0.7rem" }} />
                <span className="skeleton" style={{ width: "45%", height: "1.1rem" }} />
              </div>
            ))}
          </div>
          <SkeletonLines rows={3} cols={2} avatar={false} />
        </section>
      </div>
    </div>
  );
}

/** Exact layout skeleton for Squad -> Staff (`.staff-minimal` with department bar + `.staff-split-cards`). */
export function StaffSquadSkeleton() {
  return (
    <div className="staff-minimal" aria-busy="true" aria-label="Loading backroom staff…">
      <section className="card sq-skel-card">
        <div className="sq-skel-pills">
          <span className="skeleton" style={{ width: "92px", height: "1.7rem" }} />
          <span className="skeleton" style={{ width: "108px", height: "1.7rem" }} />
          <span className="skeleton" style={{ width: "84px", height: "1.7rem" }} />
        </div>
        <div className="sq-skel-pills sq-skel-pills-div">
          {[96, 118, 88, 104, 112, 92].map((w, i) => (
            <span key={i} className="skeleton" style={{ width: `${w}px`, height: "1.6rem", borderRadius: "99px" }} />
          ))}
        </div>
      </section>
      <div className="staff-split-cards">
        <section className="card sq-skel-card">
          <span className="skeleton" style={{ width: "140px", height: "1rem" }} />
          <SkeletonLines rows={6} cols={3} />
        </section>
        <section className="card sq-skel-card">
          <span className="skeleton" style={{ width: "160px", height: "1rem" }} />
          <SkeletonLines rows={8} cols={3} />
        </section>
      </div>
    </div>
  );
}

/** Skeleton for Squad Development matching the 2-column `.dev-movers-split` item cards. */
export function SquadDevelopmentSkeleton() {
  return (
    <div className="dev-movers-split" aria-busy="true" aria-label="Loading squad development…">
      {[0, 1].map((col) => (
        <div key={col} className="dev-mover-col">
          <span className="skeleton" style={{ width: "96px", height: "0.95rem" }} />
          <div className="sq-skel-dev-list">
            {[0, 1, 2, 3].map((r) => (
              <div key={r} className="sq-skel-dev-item">
                <div className="sq-skel-row">
                  <span className="skeleton sq-skel-avatar" />
                  <span className="skeleton" style={{ width: `${skeletonWidth(r + col * 2, 0)}%`, height: "0.85rem" }} />
                </div>
                <span className="skeleton" style={{ width: "100%", height: "7px", borderRadius: "99px" }} />
                <span className="skeleton" style={{ width: "54px", height: "1.1rem", borderRadius: "99px", justifySelf: "end" }} />
              </div>
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}
