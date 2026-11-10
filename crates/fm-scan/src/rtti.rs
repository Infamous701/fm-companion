//! Classifies a candidate vtable through MSVC x64 RTTI.
//!
//! In the Microsoft x64 C++ ABI the pointer just before a vtable leads to a Complete Object
//! Locator: a signature (1 on x64), the offset of this vtable's slot inside the complete object,
//! and image-relative RVAs of the type descriptor and of the locator itself. The type
//! descriptor holds the mangled class name (".?AV...@@"). Where each of these sits comes from
//! the layout's `abi` block.

use std::ops::Range;

use fm_layout::{Layout, LayoutError};
use fm_memory::ProcessMemory;

use crate::strings::read_cstr;

/// Value of the locator signature for x64 images (RVA-based locators).
const LOCATOR_SIGNATURE_X64: u32 = 1;
/// Every MSVC type-descriptor name for a class or struct starts like this.
const TYPE_NAME_PREFIX: &str = ".?A";
const TYPE_NAME_MAX: usize = 256;

/// Where the RTTI pieces sit, from the layout's `abi` block.
#[derive(Debug, Clone, Copy)]
pub struct RttiAbi {
    pub vtable_to_locator: u64,
    pub locator_signature: u64,
    pub locator_class_offset: u64,
    pub locator_type: u64,
    pub locator_self: u64,
    pub type_name: u64,
}

impl RttiAbi {
    pub fn from_layout(l: &Layout) -> Result<RttiAbi, LayoutError> {
        Ok(RttiAbi {
            vtable_to_locator: l.abi("vtable_to_locator")?.get(),
            locator_signature: l.abi("locator_signature")?.get(),
            locator_class_offset: l.abi("locator_class_offset")?.get(),
            locator_type: l.abi("locator_type")?.get(),
            locator_self: l.abi("locator_self")?.get(),
            type_name: l.abi("type_name")?.get(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassInfo {
    pub vtable: u64,
    /// Distance from the vtable's slot to the start of the complete object.
    pub class_offset: u32,
    /// Mangled MSVC type name, e.g. ".?AVFoo@@".
    pub type_name: String,
}

/// Returns the RTTI class of `vtable`, or `None` if it isn't a vtable with a valid locator.
pub fn class_of(
    mem: &dyn ProcessMemory,
    module: &Range<u64>,
    abi: &RttiAbi,
    vtable: u64,
) -> Option<ClassInfo> {
    let base = module.start;
    let in_module = |a: u64| module.contains(&a);

    let locator = mem.read_u64(vtable.checked_sub(abi.vtable_to_locator)?).ok()?;
    if !in_module(locator) {
        return None;
    }
    if mem.read_u32(locator + abi.locator_signature).ok()? != LOCATOR_SIGNATURE_X64 {
        return None;
    }
    // The locator records its own RVA: a strong check that this really is one.
    let self_rva = u64::from(mem.read_u32(locator + abi.locator_self).ok()?);
    if base + self_rva != locator {
        return None;
    }
    let class_offset = mem.read_u32(locator + abi.locator_class_offset).ok()?;
    let type_desc = base + u64::from(mem.read_u32(locator + abi.locator_type).ok()?);
    if !in_module(type_desc) {
        return None;
    }
    let type_name = read_cstr(mem, type_desc + abi.type_name, TYPE_NAME_MAX)?;
    if !type_name.starts_with(TYPE_NAME_PREFIX) {
        return None;
    }
    Some(ClassInfo {
        vtable,
        class_offset,
        type_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fixture;

    #[test]
    fn valid_locator_is_classified() {
        let mut f = Fixture::new();
        let vt = f.add_class(".?AVplayer@@", 0x288);
        let (mem, module) = f.build();
        let c = class_of(&mem, &module, &f.abi, vt).unwrap();
        assert_eq!(c.class_offset, 0x288);
        assert_eq!(c.type_name, ".?AVplayer@@");
        assert_eq!(c.vtable, vt);
    }

    #[test]
    fn broken_locators_are_rejected() {
        let mut f = Fixture::new();
        let good = f.add_class(".?AVgood@@", 0x10);
        let bad_sig = f.add_class(".?AVsig@@", 0x10);
        let bad_self = f.add_class(".?AVself@@", 0x10);
        let bad_name = f.add_class("not a type name", 0x10);
        f.corrupt_signature(bad_sig);
        f.corrupt_self_rva(bad_self);
        let plain = f.add_plain_pointer_target();
        let (mem, module) = f.build();
        assert!(class_of(&mem, &module, &f.abi, good).is_some());
        assert!(class_of(&mem, &module, &f.abi, bad_sig).is_none());
        assert!(class_of(&mem, &module, &f.abi, bad_self).is_none());
        assert!(class_of(&mem, &module, &f.abi, bad_name).is_none());
        assert!(class_of(&mem, &module, &f.abi, plain).is_none());
        assert!(class_of(&mem, &module, &f.abi, module.start).is_none());
    }
}
