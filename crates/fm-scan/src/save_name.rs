//! The loaded save's name (its file name without `.fm`), which tells two careers apart when
//! their managers have the same name. Read like the clock: the layout's `save` section names the
//! single-instance object by RTTI class and the offset of the string inside it.

use fm_layout::{Layout, LayoutError};
use fm_memory::ProcessMemory;

use crate::candidates::Candidates;
use crate::recognise::ClassCount;
use crate::singleton::{single_object, SingletonError};
use crate::strings::indirect;

/// The longest save name read, in bytes (file names are far shorter).
const MAX_NAME: usize = 256;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveName {
    /// The save's name, trimmed. `None` when unknown (no `save` section, or it could not be read).
    pub name: Option<String>,
    /// Whether the save is a Cloud save (`true`) or a Local one (`false`). `None` when unknown. The game allows one
    /// save name in each, so the name alone does not identify a career.
    pub cloud: Option<bool>,
    /// Why the name or the flag could not be read.
    pub problems: Vec<String>,
}

/// Reads the save name named by the layout's `save` section. A layout without that section gives
/// an unknown name and no problems (the game version simply does not have the field). Anything
/// else that goes wrong is reported in `problems`, never guessed.
pub fn read_save_name(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
) -> Result<SaveName, LayoutError> {
    let mut out = SaveName::default();
    let Some(section) = layout.section("save") else {
        return Ok(out);
    };
    let text = layout.abi("string_text")?.get();
    for (name, field) in section {
        let Some(class) = field.extra.get("class").and_then(|v| v.as_str()) else {
            out.problems.push(format!("save.{name}: the layout names no class"));
            continue;
        };
        let object = match single_object(cands, classes, class) {
            Ok(object) => object,
            Err(SingletonError::Impossible) => {
                out.problems.push(format!("save.{name}: {class} is at an impossible address"));
                continue;
            }
            Err(SingletonError::Count(n)) => {
                out.problems.push(format!("save.{name}: {class} has {n} objects in memory, expected exactly one"));
                continue;
            }
        };
        match name.as_str() {
            "name" => match indirect(mem, object + field.offset.get(), text, MAX_NAME) {
                Some(s) if s.trim().is_empty() => {}
                Some(s) => out.name = Some(s.trim().to_string()),
                None => out.problems.push(format!("save.{name}: cannot read the string at {class} + {}", field.offset)),
            },
            "cloud" => match mem.read_u32(object + field.offset.get()) {
                Ok(0) => out.cloud = Some(false),
                Ok(1) => out.cloud = Some(true),
                Ok(v) => out.problems.push(format!("save.{name}: {class} + {} holds {v}, not 0 (Local) or 1 (Cloud)", field.offset)),
                Err(e) => out.problems.push(format!("save.{name}: cannot read {class} + {}: {e}", field.offset)),
            },
            other => out.problems.push(format!("save.{other}: unknown save field")),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::collect_candidates;
    use crate::fixture::Fixture;
    use crate::recognise::classify;
    use fm_layout::Layout;
    use fm_memory::{ProcessMemory, Region};

    fn class_name(f: &Fixture) -> String {
        f.layout.field("save", "name").unwrap().extra["class"].as_str().unwrap().to_string()
    }

    fn offset(f: &Fixture) -> u64 {
        f.layout.field("save", "name").unwrap().offset.get()
    }

    /// A game with `objects` save systems; each holds `name` (`None`: a null pointer).
    fn game(objects: usize, name: Option<&str>) -> Fixture {
        let mut f = Fixture::new();
        let vt = f.add_class(&class_name(&f), 0);
        for _ in 0..objects {
            let o = f.add_big_object(vt, 0x100);
            if let Some(n) = name {
                let at = o + offset(&f);
                f.indirect_string(at, n);
            }
        }
        f
    }

    fn run(f: &Fixture, layout: &Layout) -> SaveName {
        let (mem, module) = f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, layout, &module, &cands).unwrap().classes;
        read_save_name(&mem, layout, &cands, &classes).unwrap()
    }

    #[test]
    fn reads_the_save_name() {
        let f = game(1, Some("Test G - Liverpool"));
        let s = run(&f, &f.layout);
        assert_eq!(s.name.as_deref(), Some("Test G - Liverpool"));
        assert!(s.problems.is_empty(), "{:?}", s.problems);
    }

    #[test]
    fn spaces_around_the_name_are_trimmed() {
        let f = game(1, Some("  G Infamous - Journey "));
        assert_eq!(run(&f, &f.layout).name.as_deref(), Some("G Infamous - Journey"));
    }

    #[test]
    fn a_blank_name_is_no_name_and_no_problem() {
        let f = game(1, Some("   "));
        let s = run(&f, &f.layout);
        assert_eq!(s.name, None);
        assert!(s.problems.is_empty(), "{:?}", s.problems);
    }

    #[test]
    fn a_null_pointer_is_no_name_with_a_problem() {
        let f = game(1, None);
        let s = run(&f, &f.layout);
        assert_eq!(s.name, None);
        assert!(s.problems.iter().any(|p| p.contains("save.name")), "{:?}", s.problems);
    }

    #[test]
    fn two_objects_give_no_name_and_a_problem() {
        let f = game(2, Some("A"));
        let s = run(&f, &f.layout);
        assert_eq!(s.name, None);
        assert!(s.problems.iter().any(|p| p.contains("2 objects")), "{:?}", s.problems);
    }

    #[test]
    fn no_object_gives_no_name_and_a_problem() {
        let f = game(0, None);
        let s = run(&f, &f.layout);
        assert_eq!(s.name, None);
        assert!(s.problems.iter().any(|p| p.contains("0 objects")), "{:?}", s.problems);
    }

    #[test]
    fn a_layout_without_a_save_section_is_unknown_not_an_error() {
        let f = game(1, Some("A"));
        let mut layout = f.layout.clone();
        layout.sections.remove("save");
        assert_eq!(run(&f, &layout), SaveName::default());
    }

    /// One save system holding the name "Test G - PSG" and `flag` in its Cloud/Local slot.
    fn game_with_flag(flag: u32) -> Fixture {
        let mut f = Fixture::new();
        let vt = f.add_class(&class_name(&f), 0);
        let o = f.add_big_object(vt, 0x100);
        let (name_at, flag_at) = (o + offset(&f), o + f.layout.field("save", "cloud").unwrap().offset.get());
        f.indirect_string(name_at, "Test G - PSG");
        f.w32(flag_at, flag);
        f
    }

    #[test]
    fn reads_a_cloud_save() {
        let f = game_with_flag(1);
        let s = run(&f, &f.layout);
        assert_eq!(s.cloud, Some(true));
        assert_eq!(s.name.as_deref(), Some("Test G - PSG"));
        assert!(s.problems.is_empty(), "{:?}", s.problems);
    }

    #[test]
    fn reads_a_local_save() {
        let f = game_with_flag(0);
        let s = run(&f, &f.layout);
        assert_eq!(s.cloud, Some(false));
        assert!(s.problems.is_empty(), "{:?}", s.problems);
    }

    #[test]
    fn any_other_flag_value_is_unknown_with_a_problem() {
        let f = game_with_flag(2);
        let s = run(&f, &f.layout);
        assert_eq!(s.cloud, None, "never read as Cloud");
        assert_eq!(s.name.as_deref(), Some("Test G - PSG"), "the name is still read");
        assert!(s.problems.iter().any(|p| p.contains("save.cloud")), "{:?}", s.problems);
    }

    #[test]
    fn a_layout_without_the_cloud_field_leaves_the_flag_unknown_without_a_problem() {
        let f = game_with_flag(1);
        let mut layout = f.layout.clone();
        layout.sections.get_mut("save").unwrap().remove("cloud");
        let s = run(&f, &layout);
        assert_eq!(s.cloud, None);
        assert_eq!(s.name.as_deref(), Some("Test G - PSG"));
        assert!(s.problems.is_empty(), "{:?}", s.problems);
    }
}
