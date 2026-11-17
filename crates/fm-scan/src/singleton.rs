//! Finding the one object of a class that the game keeps a single instance of (the clock's
//! managers, the save system). More or fewer than one is reported, never guessed.

use std::collections::BTreeSet;

use crate::candidates::Candidates;
use crate::recognise::ClassCount;

/// Why a class has no single object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SingletonError {
    /// An object slot lies below its class offset, so the object would start before address 0.
    Impossible,
    /// The class has this many objects in memory, not one.
    Count(usize),
}

/// The start address of the only object of `class`, or why there is not exactly one.
///
/// A class with several base parts has a vtable (and a slot) per part, so objects are counted by
/// their start (slot minus class offset), not by slot.
pub fn single_object(cands: &Candidates, classes: &[ClassCount], class: &str) -> Result<u64, SingletonError> {
    let mut objects = BTreeSet::new();
    for c in classes.iter().filter(|c| c.info.type_name == class) {
        for &slot in &cands.by_target[&c.info.vtable] {
            match slot.checked_sub(u64::from(c.info.class_offset)) {
                Some(start) => {
                    objects.insert(start);
                }
                None => return Err(SingletonError::Impossible),
            }
        }
    }
    match objects.iter().next() {
        Some(&object) if objects.len() == 1 => Ok(object),
        _ => Err(SingletonError::Count(objects.len())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::collect_candidates;
    use crate::fixture::Fixture;
    use crate::recognise::classify;
    use fm_memory::{ProcessMemory, Region};

    const CLASS: &str = ".?AVSAVE_SYSTEM@@";

    /// The object start(s) `single_object` finds for CLASS in a fixture holding `n` objects of it.
    fn find(n: usize) -> (Result<u64, SingletonError>, Vec<u64>) {
        let mut f = Fixture::new();
        let vt = f.add_class(CLASS, 0);
        let objects: Vec<u64> = (0..n).map(|_| f.add_big_object(vt, 0x100)).collect();
        let (mem, module) = f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, &f.layout, &module, &cands).unwrap().classes;
        (single_object(&cands, &classes, CLASS), objects)
    }

    #[test]
    fn one_object_gives_its_start() {
        let (found, objects) = find(1);
        assert_eq!(found, Ok(objects[0]));
    }

    #[test]
    fn two_objects_is_a_count_of_two() {
        assert_eq!(find(2).0, Err(SingletonError::Count(2)));
    }

    #[test]
    fn no_object_is_a_count_of_zero() {
        // The class is in memory (it has a vtable) but nothing points at it.
        assert_eq!(find(0).0, Err(SingletonError::Count(0)));
    }
}
