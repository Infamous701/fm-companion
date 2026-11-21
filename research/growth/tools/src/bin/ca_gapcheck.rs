use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};

const POS_NAMES: [&str; 15] = ["GK","SW","DL","DC","DR","DM","ML","MC","MR","AML","AMC","AMR","ST","WBL","WBR"];
const OF: [&str; 36] = [
    "crossing","dribbling","finishing","heading","long_shots","marking","off_the_ball","passing",
    "penalty_taking","tackling","vision","anticipation","decisions","positioning","first_touch","technique",
    "flair","corners","teamwork","work_rate","long_throws","acceleration","free_kicks","strength","stamina",
    "pace","jumping_reach","leadership","balance","bravery","aggression","agility","natural_fitness",
    "determination","composure","concentration",
];
fn sym(pi: usize) -> Option<&'static str> {
    match POS_NAMES[pi] {
        "DC"=>Some("DC"), "DL"|"DR"=>Some("FB"), "WBL"|"WBR"=>Some("WB"), "DM"=>Some("DM"),
        "MC"=>Some("MC"), "ML"|"MR"=>Some("WM"), "AMC"=>Some("AMC"), "AML"|"AMR"=>Some("W"), "ST"=>Some("ST"), _=>None
    }
}
struct P { uid: i64, dob: String, ca: f64, pos: [u8;15], attrs: Vec<f64> }
fn load(path: &str) -> (HashMap<String,usize>, Vec<P>) {
    let mut r = BufReader::new(File::open(path).unwrap());
    let mut h = String::new(); r.read_line(&mut h).unwrap();
    let cols: Vec<&str> = h.trim_end().split(',').collect();
    let mut ai = HashMap::new();
    for (i, n) in cols[22..].iter().enumerate() { ai.insert(n.to_string(), i); }
    let nt = cols.len()-2; let na = cols.len()-22;
    let mut out = Vec::new(); let mut l = String::new();
    while r.read_line(&mut l).unwrap() > 0 {
        let s = l.trim_end(); if s.is_empty() { l.clear(); continue; }
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() < nt+2 { l.clear(); continue; }
        let Ok(uid) = parts[0].parse::<i64>() else { l.clear(); continue; };
        let t = &parts[parts.len()-nt..];
        let ca: f64 = t[2].parse().unwrap_or(0.0);
        let mut pos = [0u8;15]; for i in 0..15 { pos[i] = t[5+i].parse().unwrap_or(0); }
        let attrs: Vec<f64> = (0..na).map(|i| t[20+i].parse().unwrap_or(0.0)).collect();
        if ca > 0.0 { out.push(P { uid, dob: t[0].to_string(), ca, pos, attrs }); }
        l.clear();
    }
    (ai, out)
}
fn ridge(xs: &[Vec<f64>], ys: &[f64], lam: f64) -> Vec<f64> {
    let p = xs[0].len(); let mut a = vec![vec![0.0; p+1]; p];
    for (x,&y) in xs.iter().zip(ys) { for i in 0..p { let xi=x[i]; if xi==0.0 {continue;} for j in i..p { a[i][j]+=xi*x[j]; } a[i][p]+=xi*y; } }
    for i in 0..p { for j in 0..i { a[i][j]=a[j][i]; } if i>0 { a[i][i]+=lam; } }
    for c in 0..p {
        let mut pv=c; for r in c+1..p { if a[r][c].abs()>a[pv][c].abs() { pv=r; } } a.swap(c,pv);
        let d=a[c][c]; if d.abs()<1e-12 {continue;} for j in c..=p { a[c][j]/=d; }
        for r in 0..p { if r==c {continue;} let f=a[r][c]; if f==0.0 {continue;} for j in c..=p { a[r][j]-=f*a[c][j]; } }
    }
    (0..p).map(|i| a[i][p]).collect()
}
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let (ai, p120) = load(&format!("{dir}/raw-120m.csv"));
    let lf = ai["left_foot"]; let rf = ai["right_foot"];
    let idxs: Vec<usize> = OF.iter().map(|n| ai[*n]).collect();
    // Fit quick M1 per sym group on 120m pure
    let mut mods: HashMap<&str, (Vec<f64>, Vec<f64>, f64, f64)> = HashMap::new();
    for g in ["DC","FB","WB","DM","MC","WM","AMC","W","ST"] {
        let maxo = if g=="WB" {14} else {11};
        let sub: Vec<&P> = p120.iter().filter(|p| {
            if p.pos[0]>=15 {return false;}
            let mut v: Vec<(usize,u8)> = (1..15).map(|i|(i,p.pos[i])).collect();
            v.sort_by(|a,b| b.1.cmp(&a.1));
            v[0].1==20 && v[1].1<=maxo && sym(v[0].0)==Some(g)
        }).collect();
        let ys: Vec<f64> = sub.iter().map(|p| p.ca).collect();
        let x0: Vec<Vec<f64>> = sub.iter().map(|p| {
            let mut x=vec![1.0]; for &i in &idxs { x.push(p.attrs[i]/5.0); } x.push(p.attrs[lf].min(p.attrs[rf])/5.0); x
        }).collect();
        let w0 = ridge(&x0, &ys, 0.5);
        let wp: Vec<f64> = (0..36).map(|i| w0[1+i].max(0.0)).collect();
        let wwf = w0[37].max(0.0);
        let ws: f64 = wp.iter().sum::<f64>() + wwf;
        let x1: Vec<Vec<f64>> = sub.iter().enumerate().map(|(k,p)| {
            let mut x = x0[k].clone();
            let wf = p.attrs[lf].min(p.attrs[rf])/5.0;
            let wm = (idxs.iter().enumerate().map(|(i,&idx)| wp[i]*p.attrs[idx]/5.0).sum::<f64>() + wwf*wf)/ws;
            let cs = (idxs.iter().enumerate().map(|(i,&idx)| wp[i]*(p.attrs[idx]/5.0-wm).clamp(-1.9,1.9)).sum::<f64>() + wwf*(wf-wm).clamp(-1.9,1.9))/ws;
            x.push(cs); x
        }).collect();
        let w1 = ridge(&x1, &ys, 0.5);
        mods.insert(g, (w1, wp, wwf, ws));
    }
    let pred = |p: &P, g: &str| -> f64 {
        let (w1, wp, wwf, ws) = &mods[g];
        let wf = p.attrs[lf].min(p.attrs[rf])/5.0;
        let mut lin = w1[0] + w1[37]*wf;
        let mut wm = wwf*wf;
        for (i,&idx) in idxs.iter().enumerate() { let v=p.attrs[idx]/5.0; lin+=w1[1+i]*v; wm+=wp[i]*v; }
        wm /= ws;
        let cs = (idxs.iter().enumerate().map(|(i,&idx)| wp[i]*(p.attrs[idx]/5.0-wm).clamp(-1.9,1.9)).sum::<f64>() + wwf*(wf-wm).clamp(-1.9,1.9))/ws;
        lin + w1[38]*cs
    };
    // Check 2-pos players (pos1==20, pos2>=15, pos3<=10) binned by gap = RCA2 - RCA1 from -20 to +20!
    println!("=== 2-POS PLAYERS (1st=20, 2nd>=15, 3rd<=10): CA - RCA1 vs (RCA2 - RCA1) ===");
    let mut bins: HashMap<i32, (usize, f64, f64, usize)> = HashMap::new(); // (n, sum(CA-R1), sum(|CA-R1|), n_CA_lt_R1_by_3)
    for p in &p120 {
        if p.pos[0]>=15 || p.ca < 25.0 { continue; }
        let mut v: Vec<(usize,u8)> = (1..15).map(|i|(i,p.pos[i])).collect();
        v.sort_by(|a,b| b.1.cmp(&a.1));
        if v[0].1 != 20 || v[1].1 < 15 || v[2].1 > 10 { continue; }
        let (Some(g1), Some(g2)) = (sym(v[0].0), sym(v[1].0)) else { continue; };
        if g1 == g2 { continue; }
        let r1 = pred(p, g1); let r2 = pred(p, g2);
        let gap = r2 - r1;
        let b = ((gap / 4.0).floor() as i32 * 4).clamp(-20, 20);
        let e = bins.entry(b).or_insert((0,0.0,0.0,0));
        e.0 += 1; e.1 += p.ca - r1; e.2 += (p.ca - r1).abs();
        if p.ca < r1 - 3.0 { e.3 += 1; }
    }
    let mut ks: Vec<i32> = bins.keys().copied().collect(); ks.sort();
    for k in ks {
        let (n, s, sa, lt) = bins[&k];
        if n >= 20 {
            println!("  gap [{:+3},{:+3}) (n={:<5}): mean(CA-R1)={:+.3}  MAE_vs_R1={:.3}  pct(CA<R1-3)={:.1}%",
                k, k+4, n, s/n as f64, sa/n as f64, 100.0*lt as f64/n as f64);
        }
    }
}
