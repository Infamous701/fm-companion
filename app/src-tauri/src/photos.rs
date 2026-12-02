//! Player and staff photos, and club badges, competition logos and nation flags, found the way the game finds them.
//!
//! FM keeps pictures in `Documents/Sports Interactive/Football Manager NN/graphics`. A picture pack
//! has a `config.xml` that maps each picture to a place in the game's resource system, e.g.
//! `<record from="face_7458500" to="graphics/pictures/person/7458500/portrait"/>`, or for a generated
//! regen `from="Albania/PP11Albania0001" to="graphics/pictures/person/r-2002075319/portrait"`. The
//! `from` is a file next to the config (without its extension); the number in `to` is the person's
//! unique ID, the same ID the scanner stores. Nothing is copied or stored: the file is read where it
//! is, when a profile asks for it.
//!
//! Logo packs use the same mechanism: `graphics/pictures/club/676/logo` (a club's badge),
//! `graphics/pictures/comp/11/logo` (a competition's), `graphics/pictures/nation/765/flag` (a nation's flag), keyed
//! by the game's own IDs, which the scanner stores too.
//!
//! The lookup is built once from every config under the graphics folder. When two configs map the
//! same ID, the first one (in path order) wins. A person with no mapping has no photo, and a mapping
//! made since the lookup was built (the user re-runs a regen tool) is found by rebuilding it.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many folder levels, the graphics folder itself included, are searched for a `config.xml`:
/// `graphics/sortitoutsi_cutout_megapack/sortitoutsi/faces/config.xml` is the fourth; logo packs go deeper
/// (`graphics/Megapack TCM26/Logos TCM26/Men/Europe/England/Clubs/config.xml` is the seventh).
const CONFIG_DEPTH: usize = 8;
/// A miss rebuilds the lookup only if it is older than this, so a profile for someone with no photo
/// does not rescan the folders every time.
const REBUILD_AFTER: Duration = Duration::from_secs(30);
/// Pictures are small; anything bigger than this is not a portrait.
const MAX_PICTURE_BYTES: u64 = 4 * 1024 * 1024;

/// What a picture is of; each kind is keyed by the game's ID for that kind of thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PictureKind {
    /// A player's or staff member's portrait (`pictures/person/<id>/portrait`).
    Person,
    /// A club's badge (`pictures/club/<id>/logo`).
    Club,
    /// A competition's logo (`pictures/comp/<id>/logo`).
    Competition,
    /// A nation's flag (`pictures/nation/<id>/flag`; packs also map a federation crest as `logo`).
    Nation,
    /// A team's 2D home kit (`pictures/team/<id>/kits/home`, for clubs and national teams).
    Kit,
}

#[derive(Default)]
struct Index {
    paths: HashMap<(PictureKind, u32), PathBuf>,
    built: Option<Instant>,
    /// The `Root::generation` it was built for; a lookup for an older folder is stale.
    generation: u64,
}

/// Where the graphics folder came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PhotosSource {
    /// The user chose it in the app.
    Chosen,
    /// The `FM_GRAPHICS` environment variable.
    Environment,
    /// Found under the user's Documents.
    Automatic,
    /// Nothing usable: no folder was chosen or found, or the chosen one is gone.
    None,
}

/// What the Photos card shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct PhotosStatus {
    /// The folder pictures are read from; `None` when there is no usable one.
    pub folder: Option<String>,
    pub source: PhotosSource,
    /// The folder the user chose, even if it no longer exists (so the card can say so).
    pub chosen: Option<String>,
    /// How many people have a picture mapped; `None` while the lookup is being built (a few seconds,
    /// longer with big packs on a slow disk).
    pub mapped: Option<u32>,
}

struct Root {
    folder: Option<PathBuf>,
    source: PhotosSource,
    chosen: Option<String>,
    /// Counts folder changes, so a lookup built for an earlier folder is never used.
    generation: u64,
}

pub struct Photos {
    root: Mutex<Root>,
    index: Mutex<Index>,
    env: Option<String>,
    home: Option<PathBuf>,
}

impl Photos {
    /// `chosen` is the folder the user picked (saved in the database), if any. It wins over `env`
    /// (`FM_GRAPHICS`), which wins over looking under `home`'s Documents.
    pub fn new(chosen: Option<String>, env: Option<String>, home: Option<PathBuf>) -> Photos {
        let root = resolve(chosen.as_deref(), env.as_deref(), home.as_deref());
        Photos { root: Mutex::new(root), index: Mutex::new(Index::default()), env, home }
    }

    /// Changes the folder the user chose (`None` goes back to finding it by itself) and drops the
    /// lookup, which is rebuilt on the next `warm` or `data_url`.
    pub fn set_chosen(&self, chosen: Option<String>) {
        let mut next = resolve(chosen.as_deref(), self.env.as_deref(), self.home.as_deref());
        if let Ok(mut r) = self.root.lock() {
            next.generation = r.generation + 1;
            *r = next;
        }
    }

    /// Never waits, even while the lookup is being built (then `mapped` is `None`).
    pub fn status(&self) -> PhotosStatus {
        let Ok(r) = self.root.lock() else {
            return PhotosStatus { folder: None, source: PhotosSource::None, chosen: None, mapped: None };
        };
        let mapped = match self.index.try_lock() {
            Ok(index) if index.built.is_some() && index.generation == r.generation => {
                let people = index.paths.keys().filter(|(k, _)| *k == PictureKind::Person).count();
                Some(u32::try_from(people).unwrap_or(u32::MAX))
            }
            _ => None,
        };
        PhotosStatus { folder: r.folder.as_ref().map(|p| p.display().to_string()), source: r.source, chosen: r.chosen.clone(), mapped }
    }

    /// The folder to read, with `index` rebuilt first if it was built for another folder (or not at all).
    fn current(&self, index: &mut Index) -> Option<PathBuf> {
        let (folder, generation) = {
            let r = self.root.lock().ok()?;
            (r.folder.clone()?, r.generation)
        };
        if index.built.is_none() || index.generation != generation {
            *index = build_index(&folder, generation);
        }
        Some(folder)
    }

    /// Builds the lookup now if it has not been built, so the first profile does not wait for it.
    pub fn warm(&self) {
        if let Ok(mut index) = self.index.lock() {
            self.current(&mut index);
        }
    }

    /// The photo of this person as a `data:` URL, or `None` if the game's pictures have none for them.
    pub fn data_url(&self, uid: u32) -> Option<String> {
        self.picture(PictureKind::Person, uid)
    }

    /// The picture of this person, club, competition or nation as a `data:` URL, or `None` if the packs
    /// have none for it.
    pub fn picture(&self, kind: PictureKind, uid: u32) -> Option<String> {
        let (bytes, mime) = self.picture_bytes(kind, uid, true)?;
        Some(format!("data:{mime};base64,{}", base64(&bytes)))
    }

    /// The picture's file contents and its media type, for serving it as an image (the `pic` address).
    ///
    /// `rebuild_on_miss`: a miss rebuilds the lookup (at most every 30 s), so a picture added since shows up. A single
    /// profile asks for that; list rows do not: a page has several people and clubs with no picture, and a rebuild takes
    /// about 2 s with big packs and holds every other picture up meanwhile.
    pub fn picture_bytes(&self, kind: PictureKind, uid: u32, rebuild_on_miss: bool) -> Option<(Vec<u8>, &'static str)> {
        let mut index = self.index.lock().ok()?;
        let folder = self.current(&mut index)?;
        let key = (kind, uid);
        if let Some(found) = index.paths.get(&key).and_then(|p| read_picture_bytes(p)) {
            return Some(found);
        }
        // Not found: the mapping may be newer than the lookup (a regen tool was run since).
        if rebuild_on_miss && index.built.is_some_and(|b| b.elapsed() >= REBUILD_AFTER) {
            *index = build_index(&folder, index.generation);
            return index.paths.get(&key).and_then(|p| read_picture_bytes(p));
        }
        None
    }
}

/// A chosen folder must exist (a folder that has gone is reported, not silently replaced by another);
/// otherwise `FM_GRAPHICS`, otherwise the folder found under Documents.
fn resolve(chosen: Option<&str>, env: Option<&str>, home: Option<&Path>) -> Root {
    let chosen = chosen.map(str::trim).filter(|c| !c.is_empty());
    if let Some(c) = chosen {
        let p = PathBuf::from(c);
        let ok = p.is_dir();
        return Root {
            folder: ok.then(|| graphics_inside(&p)),
            source: if ok { PhotosSource::Chosen } else { PhotosSource::None },
            chosen: Some(c.to_string()),
            generation: 0,
        };
    }
    if let Some(p) = env.map(str::trim).filter(|e| !e.is_empty()).map(PathBuf::from).filter(|p| p.is_dir()) {
        return Root { folder: Some(graphics_inside(&p)), source: PhotosSource::Environment, chosen: None, generation: 0 };
    }
    match find_graphics(home) {
        Some(p) => Root { folder: Some(p), source: PhotosSource::Automatic, chosen: None, generation: 0 },
        None => Root { folder: None, source: PhotosSource::None, chosen: None, generation: 0 },
    }
}

/// A folder picked one or two levels above the graphics folder still works: the game folder
/// (`Football Manager 27`) holds `graphics`, and `Sports Interactive` holds the game folders. Anything
/// else is used as it is.
fn graphics_inside(picked: &Path) -> PathBuf {
    let direct = picked.join("graphics");
    if direct.is_dir() {
        return direct;
    }
    newest_graphics_in(picked).unwrap_or_else(|| picked.to_path_buf())
}

/// The `graphics` folder of the newest `Football Manager NN` directly inside `base`.
fn newest_graphics_in(base: &Path) -> Option<PathBuf> {
    let mut games: Vec<PathBuf> = fs::read_dir(base)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("Football Manager")))
        .collect();
    games.sort();
    games.into_iter().rev().map(|g| g.join("graphics")).find(|g| g.is_dir())
}

/// The graphics folder of the newest `Football Manager NN` under the user's Documents (also tried
/// under OneDrive).
pub fn find_graphics(home: Option<&Path>) -> Option<PathBuf> {
    let home = home?;
    [home.join("Documents"), home.join("OneDrive").join("Documents")]
        .iter()
        .find_map(|documents| newest_graphics_in(&documents.join("Sports Interactive")))
}

fn build_index(root: &Path, generation: u64) -> Index {
    let mut configs = Vec::new();
    collect_configs(root, 0, &mut configs);
    configs.sort();
    let mut paths = HashMap::new();
    for config in configs {
        let Ok(bytes) = fs::read(&config) else { continue };
        let Some(dir) = config.parent() else { continue };
        parse_config(&String::from_utf8_lossy(&bytes), dir, &mut paths);
    }
    Index { paths, built: Some(Instant::now()), generation }
}

fn collect_configs(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd.filter_map(Result::ok) {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_dir() {
            if depth + 1 < CONFIG_DEPTH {
                collect_configs(&path, depth + 1, out);
            }
        } else if entry.file_name().to_str().is_some_and(|n| n.eq_ignore_ascii_case("config.xml") || n.eq_ignore_ascii_case("_config.xml")) {
            out.push(path);
        }
    }
}

/// What a `to` maps: person portraits (an ID may carry the regen prefix `r-`), club and competition logos,
/// nation flags, and 2D home kits (`team/<id>/kits/home`). Anything else (3D kit textures, a person's small icon,
/// a nation's crest) is not used.
fn picture_of(to: &str) -> Option<(PictureKind, u32)> {
    let rest = to.strip_prefix("graphics/pictures/")?;
    let mut parts = rest.split('/');
    let (group, id, name) = (parts.next()?, parts.next()?, parts.next()?);
    if let Some(fourth) = parts.next() {
        if parts.next().is_none() && group == "team" && name == "kits" && fourth == "home" {
            return Some((PictureKind::Kit, id.parse().ok()?));
        }
        return None;
    }
    let kind = match (group, name) {
        ("person", "portrait") => PictureKind::Person,
        ("club", "logo") => PictureKind::Club,
        ("comp", "logo") => PictureKind::Competition,
        ("nation", "flag") => PictureKind::Nation,
        _ => return None,
    };
    let id = if kind == PictureKind::Person { id.strip_prefix("r-").unwrap_or(id) } else { id };
    Some((kind, id.parse().ok()?))
}

/// Adds the pictures of one config to `out`: (kind, ID) -> the picture file, without its extension yet.
/// Records for anything else are skipped, and so is a `from` that would leave the pack's folder. The first
/// mapping of a (kind, ID) is kept.
fn parse_config(text: &str, dir: &Path, out: &mut HashMap<(PictureKind, u32), PathBuf>) {
    let mut rest = text;
    while let Some(at) = rest.find("<record from=\"") {
        rest = &rest[at + "<record from=\"".len()..];
        let Some(end) = rest.find('"') else { break };
        let from = &rest[..end];
        let after = &rest[end + 1..];
        let Some(to_at) = after.find("to=\"") else { break };
        // `to` belongs to this record only if no other record starts before it.
        if after[..to_at].contains('<') {
            continue;
        }
        let to_rest = &after[to_at + 4..];
        let Some(to_end) = to_rest.find('"') else { break };
        let to = &to_rest[..to_end];
        rest = &to_rest[to_end..];

        let Some(key) = picture_of(to) else { continue };
        if from.is_empty() || from.contains("..") || from.contains(':') || from.starts_with('/') || from.starts_with('\\') {
            continue;
        }
        out.entry(key).or_insert_with(|| dir.join(from));
    }
}

/// Which picture a `pic` address asks for: `person/7458500`, `club/676`, `comp/11` or `nation/765` (also with the
/// slash percent-encoded, as the window's address helper writes it, and with a leading slash). A regen's ID is asked
/// for as the plain number the database stores (the packs' `r-` prefix is dropped when the lookup is built).
pub fn picture_for_path(path: &str) -> Option<(PictureKind, u32)> {
    let path = path.trim_start_matches('/').replace("%2F", "/").replace("%2f", "/");
    let (group, id) = path.split_once('/')?;
    let kind = match group {
        "person" => PictureKind::Person,
        "club" => PictureKind::Club,
        "comp" => PictureKind::Competition,
        "nation" => PictureKind::Nation,
        "kit" => PictureKind::Kit,
        _ => return None,
    };
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((kind, id.parse().ok()?))
}

/// Reads the picture at `stem` plus a known extension: its bytes and media type.
fn read_picture_bytes(stem: &Path) -> Option<(Vec<u8>, &'static str)> {
    for ext in ["png", "jpg", "jpeg"] {
        let mut name = stem.as_os_str().to_owned();
        name.push(".");
        name.push(ext);
        let path = PathBuf::from(name);
        let Ok(meta) = fs::metadata(&path) else { continue };
        if !meta.is_file() || meta.len() > MAX_PICTURE_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(&path) else { continue };
        let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
            "image/png"
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            "image/jpeg"
        } else {
            continue;
        };
        return Some((bytes, mime));
    }
    None
}

fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        out.push(A[(n >> 18) as usize & 63] as char);
        out.push(A[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { A[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { A[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh empty folder under the system temp directory.
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fm-photos-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

    #[test]
    fn a_pic_address_names_a_club_competition_or_nation_and_nothing_else() {
        assert_eq!(picture_for_path("/club/676"), Some((PictureKind::Club, 676)));
        assert_eq!(picture_for_path("club%2F676"), Some((PictureKind::Club, 676)), "the slash as the address helper encodes it");
        assert_eq!(picture_for_path("/comp%2f11"), Some((PictureKind::Competition, 11)));
        assert_eq!(picture_for_path("nation/765"), Some((PictureKind::Nation, 765)));
        assert_eq!(picture_for_path("kit/1708"), Some((PictureKind::Kit, 1708)));
        assert_eq!(picture_of("graphics/pictures/team/1708/kits/home"), Some((PictureKind::Kit, 1708)));
        assert_eq!(picture_of("graphics/pictures/team/1708/kits/away"), None);
        assert_eq!(picture_of("graphics/pictures/team/1708/kit_textures/home"), None);
        assert_eq!(picture_for_path("person%2F2002075319"), Some((PictureKind::Person, 2002075319)), "a regen, by its plain ID");
        for bad in ["person/r-5", "club/", "club/12a", "club/-1", "club/1/2", "kits/1", "", "/", "club/../1"] {
            assert_eq!(picture_for_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn base64_matches_the_standard_examples() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn a_config_maps_players_and_regens_and_skips_everything_else() {
        let dir = Path::new("g/pack");
        let mut out = HashMap::new();
        parse_config(
            r#"<record><list id="maps">
              <record from="face_7458500" to="graphics/pictures/person/7458500/portrait"/>
              <record from="Albania/PP11Albania0001" to="graphics/pictures/person/r-2002075319/portrait"/>
              <record from="logo_1" to="graphics/pictures/clubs/1/logo"/>
              <record from="face_9" to="graphics/pictures/person/9/portrait_small"/>
              <record from="../outside" to="graphics/pictures/person/10/portrait"/>
              <record from="face_x" to="graphics/pictures/person/notanumber/portrait"/>
            </list></record>"#,
            dir,
            &mut out,
        );
        assert_eq!(out.len(), 2);
        assert_eq!(out[&(PictureKind::Person, 7458500)], dir.join("face_7458500"));
        assert_eq!(out[&(PictureKind::Person, 2002075319)], dir.join("Albania/PP11Albania0001"));
    }

    #[test]
    fn a_logo_pack_maps_club_badges_competition_logos_and_nation_flags_apart_from_people() {
        let dir = Path::new("g/logos");
        let mut out = HashMap::new();
        parse_config(
            r#"<record from="TCM1_676" to="graphics/pictures/club/676/logo"/>
               <record from="TCM2_11" to="graphics/pictures/comp/11/logo"/>
               <record from="TCM3_765" to="graphics/pictures/nation/765/logo"/>
               <record from="europe/eng" to="graphics/pictures/nation/765/flag"/>
               <record from="europe/eng_small" to="graphics/pictures/nation/765/icon"/>
               <record from="face_676" to="graphics/pictures/person/676/portrait"/>
               <record from="r_club" to="graphics/pictures/club/r-5/logo"/>"#,
            dir,
            &mut out,
        );
        assert_eq!(out[&(PictureKind::Club, 676)], dir.join("TCM1_676"));
        assert_eq!(out[&(PictureKind::Competition, 11)], dir.join("TCM2_11"));
        assert_eq!(out[&(PictureKind::Nation, 765)], dir.join("europe/eng"), "the flag, not the federation crest");
        assert_eq!(out[&(PictureKind::Person, 676)], dir.join("face_676"), "the same number as a club is someone else");
        assert_eq!(out.len(), 4, "crests, small icons and a club ID with the regen prefix are not used");
    }

    #[test]
    fn the_first_mapping_of_an_id_wins() {
        let mut out = HashMap::new();
        let text = |f: &str| format!(r#"<record from="{f}" to="graphics/pictures/person/5/portrait"/>"#);
        parse_config(&text("first"), Path::new("a"), &mut out);
        parse_config(&text("second"), Path::new("b"), &mut out);
        assert_eq!(out[&(PictureKind::Person, 5)], Path::new("a").join("first"));
    }

    #[test]
    fn a_record_without_a_to_does_not_borrow_the_next_ones() {
        let mut out = HashMap::new();
        parse_config(
            r#"<record from="a"/><record from="b" to="graphics/pictures/person/6/portrait"/>"#,
            Path::new("d"),
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[&(PictureKind::Person, 6)], Path::new("d").join("b"));
    }

    #[test]
    fn finds_a_photo_through_the_configs_and_ignores_a_file_that_is_not_a_picture() {
        let root = temp("lookup");
        let pack = root.join("pack/faces");
        fs::create_dir_all(&pack).unwrap();
        fs::write(
            pack.join("config.xml"),
            r#"<record from="face_1" to="graphics/pictures/person/1/portrait"/>
               <record from="face_2" to="graphics/pictures/person/2/portrait"/>
               <record from="face_3" to="graphics/pictures/person/3/portrait"/>"#,
        )
        .unwrap();
        fs::write(pack.join("face_1.png"), PNG).unwrap();
        fs::write(pack.join("face_2.png"), b"not an image").unwrap();

        let photos = Photos::new(Some(root.display().to_string()), None, None);
        let url = photos.data_url(1).expect("person 1 has a picture");
        assert_eq!(url, format!("data:image/png;base64,{}", base64(&PNG)));
        assert_eq!(photos.data_url(2), None, "a file that is not a picture is not shown");
        assert_eq!(photos.data_url(3), None, "mapped, but the file is missing");
        assert_eq!(photos.data_url(4), None, "not mapped");
        let _ = fs::remove_dir_all(&root);
    }

    /// Against the real graphics folder (the game's pictures on this machine):
    /// `cargo test -p fm-app --release --lib photos::tests::real_graphics -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_graphics() {
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
        let photos = Photos::new(None, std::env::var("FM_GRAPHICS").ok(), home);
        let root = PathBuf::from(photos.status().folder.expect("no graphics folder found"));
        println!("graphics: {}", root.display());
        let t = Instant::now();
        let index = build_index(&root, 0);
        let count = |kind| index.paths.keys().filter(|(k, _)| *k == kind).count();
        println!(
            "lookup built in {:.2?}: {} people, {} clubs, {} competitions, {} nations mapped",
            t.elapsed(),
            count(PictureKind::Person),
            count(PictureKind::Club),
            count(PictureKind::Competition),
            count(PictureKind::Nation)
        );
        let regens = index.paths.keys().filter(|(k, id)| *k == PictureKind::Person && *id >= 2_000_000_000).count();
        println!("  of which ids from 2,000,000,000 up (regens and newgens): {regens}");
        let photos = Photos::new(Some(root.display().to_string()), None, None);
        for (name, uid) in [("Messi", 7_458_500u32), ("Mile Svilar", 18_087_914), ("Mbappé", 85_139_014), ("a regen", 2_002_075_319)] {
            let t = Instant::now();
            let url = photos.data_url(uid);
            println!("  {name} ({uid}): {} in {:.2?}", url.as_ref().map(|u| format!("{} chars, {}", u.len(), &u[..22])).unwrap_or("none".into()), t.elapsed());
        }
        for (name, kind, uid) in [
            ("Liverpool badge", PictureKind::Club, 676u32),
            ("Premier League logo", PictureKind::Competition, 11),
            ("England flag", PictureKind::Nation, 765),
            ("Brazil flag", PictureKind::Nation, 1651),
        ] {
            let url = photos.picture(kind, uid);
            println!("  {name}: {}", url.as_ref().map(|u| format!("{} chars, {}", u.len(), &u[..22])).unwrap_or("none".into()));
        }
    }

    #[test]
    fn no_graphics_folder_means_no_photos() {
        let photos = Photos::new(None, None, None);
        assert_eq!(photos.data_url(1), None);
        let s = photos.status();
        assert_eq!((s.folder, s.source, s.mapped), (None, PhotosSource::None, None));
    }

    #[test]
    fn finds_the_newest_game_folder_under_documents() {
        let home = temp("home");
        for game in ["Football Manager 26", "Football Manager 27"] {
            fs::create_dir_all(home.join("Documents/Sports Interactive").join(game).join("graphics")).unwrap();
        }
        let found = find_graphics(Some(&home)).unwrap();
        assert!(found.ends_with("Football Manager 27/graphics"), "{found:?}");
        assert_eq!(find_graphics(None), None);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn the_chosen_folder_wins_over_the_environment_and_the_automatic_one() {
        let home = temp("priority-home");
        fs::create_dir_all(home.join("Documents/Sports Interactive/Football Manager 27/graphics")).unwrap();
        let env = temp("priority-env");
        let chosen = temp("priority-chosen");
        let s = |c: Option<&Path>, e: Option<&Path>| {
            Photos::new(c.map(|p| p.display().to_string()), e.map(|p| p.display().to_string()), Some(home.clone())).status()
        };

        let a = s(Some(&chosen), Some(&env));
        assert_eq!((a.source, a.folder), (PhotosSource::Chosen, Some(chosen.display().to_string())));
        let b = s(None, Some(&env));
        assert_eq!((b.source, b.folder), (PhotosSource::Environment, Some(env.display().to_string())));
        let c = s(None, None);
        assert_eq!(c.source, PhotosSource::Automatic);
        // an environment folder that does not exist falls through to the automatic one
        assert_eq!(s(None, Some(&home.join("nope"))).source, PhotosSource::Automatic);
        for d in [&home, &env, &chosen] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_folder_picked_above_graphics_steps_into_it() {
        let si = temp("above");
        let game = si.join("Football Manager 27");
        let g = game.join("graphics");
        fs::create_dir_all(&g).unwrap();
        fs::create_dir_all(si.join("Football Manager 26/graphics")).unwrap();
        let folder = |p: &Path| Photos::new(Some(p.display().to_string()), None, None).status().folder;

        assert_eq!(folder(&g), Some(g.display().to_string()), "graphics itself is used as it is");
        assert_eq!(folder(&game), Some(g.display().to_string()), "the game folder holds graphics");
        assert_eq!(folder(&si), Some(g.display().to_string()), "Sports Interactive holds game folders: the newest");
        let other = si.join("elsewhere");
        fs::create_dir_all(&other).unwrap();
        assert_eq!(folder(&other), Some(other.display().to_string()), "a folder with neither is used as it is");
        let _ = fs::remove_dir_all(&si);
    }

    #[test]
    fn a_chosen_folder_that_has_gone_is_reported_and_not_replaced() {
        let home = temp("gone-home");
        fs::create_dir_all(home.join("Documents/Sports Interactive/Football Manager 27/graphics")).unwrap();
        let missing = home.join("deleted-folder");
        let photos = Photos::new(Some(missing.display().to_string()), None, Some(home.clone()));
        let s = photos.status();
        assert_eq!((s.source, s.folder, s.chosen), (PhotosSource::None, None, Some(missing.display().to_string())));
        assert_eq!(photos.data_url(1), None);

        // going back to automatic finds the game's folder again
        photos.set_chosen(None);
        assert_eq!(photos.status().source, PhotosSource::Automatic);
        let _ = fs::remove_dir_all(&home);
    }

    #[test]
    fn changing_the_folder_drops_the_lookup_and_status_counts_the_people() {
        let a = temp("swap-a");
        let b = temp("swap-b");
        for (dir, id) in [(&a, 1), (&b, 2)] {
            fs::write(dir.join("config.xml"), format!(r#"<record from="f{id}" to="graphics/pictures/person/{id}/portrait"/>"#)).unwrap();
            fs::write(dir.join(format!("f{id}.png")), PNG).unwrap();
        }
        let photos = Photos::new(Some(a.display().to_string()), None, None);
        assert_eq!(photos.status().mapped, None, "not built yet");
        assert!(photos.data_url(1).is_some());
        assert_eq!(photos.status().mapped, Some(1));
        assert_eq!(photos.data_url(2), None);

        photos.set_chosen(Some(b.display().to_string()));
        assert_eq!(photos.status().mapped, None, "the old lookup is gone");
        assert!(photos.data_url(2).is_some());
        assert_eq!(photos.data_url(1), None);
        for d in [&a, &b] {
            let _ = fs::remove_dir_all(d);
        }
    }

    #[test]
    fn a_folder_with_no_picture_packs_maps_nobody() {
        let empty = temp("empty");
        let photos = Photos::new(Some(empty.display().to_string()), None, None);
        photos.warm();
        let s = photos.status();
        assert_eq!((s.source, s.mapped), (PhotosSource::Chosen, Some(0)));
        let _ = fs::remove_dir_all(&empty);
    }
}
