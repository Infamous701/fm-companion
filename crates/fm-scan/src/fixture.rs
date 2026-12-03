//! Builds a fake game process for tests: a module image holding real MSVC-style RTTI
//! structures, and a heap of objects laid out with the real fm27 layout. All positions come
//! from the layout file, so the tests hold no offsets of their own.

use std::collections::HashMap;
use std::ops::Range;

use fm_layout::{Layout, LayoutSet};
use fm_memory::{FakeMemory, Module, Region};

use crate::rtti::RttiAbi;

const MODULE_BASE: u64 = 0x1_4000_0000;
const MODULE_SIZE: usize = 0x2_0000;
const HEAP_BASE: u64 = 0x10_0000_0000;
const HEAP_SIZE: usize = 0x4_0000;

pub struct Fixture {
    pub layout: Layout,
    pub abi: RttiAbi,
    text: u64,
    image: Vec<u8>,
    heap: Vec<u8>,
    image_next: usize,
    heap_next: usize,
    locators: HashMap<u64, u64>,
    class_offsets: HashMap<u64, u64>,
}

impl Fixture {
    pub fn new() -> Fixture {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../layouts");
        let layout = LayoutSet::load_dir(dir).unwrap().get("fm27-27.0").unwrap().clone();
        let abi = RttiAbi::from_layout(&layout).unwrap();
        let text = layout.abi("string_text").unwrap().get();
        Fixture {
            layout,
            abi,
            text,
            image: vec![0; MODULE_SIZE],
            heap: vec![0; HEAP_SIZE],
            image_next: 0x1000,
            heap_next: 0x100,
            locators: HashMap::new(),
            class_offsets: HashMap::new(),
        }
    }

    fn image_alloc(&mut self, size: usize) -> u64 {
        let at = self.image_next;
        self.image_next = (at + size + 0xF) & !0xF;
        assert!(self.image_next <= MODULE_SIZE);
        MODULE_BASE + at as u64
    }

    fn heap_alloc(&mut self, size: usize) -> u64 {
        let at = self.heap_next;
        self.heap_next = (at + size + 0xF) & !0xF;
        assert!(self.heap_next <= HEAP_SIZE);
        HEAP_BASE + at as u64
    }

    fn bytes_at(&mut self, addr: u64, len: usize) -> &mut [u8] {
        if (MODULE_BASE..MODULE_BASE + MODULE_SIZE as u64).contains(&addr) {
            let o = (addr - MODULE_BASE) as usize;
            &mut self.image[o..o + len]
        } else {
            let o = (addr - HEAP_BASE) as usize;
            &mut self.heap[o..o + len]
        }
    }

    pub fn w64(&mut self, addr: u64, v: u64) {
        self.bytes_at(addr, 8).copy_from_slice(&v.to_le_bytes());
    }
    pub fn w32(&mut self, addr: u64, v: u32) {
        self.bytes_at(addr, 4).copy_from_slice(&v.to_le_bytes());
    }
    pub fn w16(&mut self, addr: u64, v: u16) {
        self.bytes_at(addr, 2).copy_from_slice(&v.to_le_bytes());
    }
    pub fn w8(&mut self, addr: u64, v: u8) {
        self.bytes_at(addr, 1)[0] = v;
    }

    /// Reads a u64 back from the image being built.
    pub fn mem_u64(&mut self, addr: u64) -> u64 {
        u64::from_le_bytes(self.bytes_at(addr, 8).try_into().unwrap())
    }

    /// Writes a `nested_string` at `at`: `[at]` -> outer, `[outer]` -> string object.
    pub fn nested_string(&mut self, at: u64, s: &str) {
        let obj = self.string(s);
        let outer = self.heap_alloc(8);
        self.w64(outer, obj);
        self.w64(at, outer);
    }

    /// Writes an `indirect_string` at `at`: `[at]` -> string object.
    pub fn indirect_string(&mut self, at: u64, s: &str) {
        let obj = self.string(s);
        self.w64(at, obj);
    }

    /// A zeroed heap block of `size` bytes; returns its address.
    pub fn alloc(&mut self, size: usize) -> u64 {
        self.heap_alloc(size)
    }

    /// A type descriptor, a Complete Object Locator and a vtable. Returns the vtable address.
    pub fn add_class(&mut self, name: &str, class_offset: u32) -> u64 {
        let a = self.abi;
        let td = self.image_alloc(a.type_name as usize + name.len() + 1);
        let n = name.len();
        self.bytes_at(td + a.type_name, n).copy_from_slice(name.as_bytes());

        let col = self.image_alloc(a.locator_self as usize + 4);
        self.w32(col + a.locator_signature, 1);
        self.w32(col + a.locator_class_offset, class_offset);
        self.w32(col + a.locator_type, (td - MODULE_BASE) as u32);
        self.w32(col + a.locator_self, (col - MODULE_BASE) as u32);

        let slot = self.image_alloc(a.vtable_to_locator as usize + 8);
        let vt = slot + a.vtable_to_locator;
        self.w64(slot, col);
        self.locators.insert(vt, col);
        self.class_offsets.insert(vt, u64::from(class_offset));
        vt
    }

    pub fn corrupt_signature(&mut self, vt: u64) {
        let col = self.locators[&vt];
        self.w32(col + self.abi.locator_signature, 0);
    }

    pub fn corrupt_self_rva(&mut self, vt: u64) {
        let col = self.locators[&vt];
        self.w32(col + self.abi.locator_self, 0x10);
    }

    /// An address inside the module that is not a vtable (nothing valid before it).
    pub fn add_plain_pointer_target(&mut self) -> u64 {
        self.image_alloc(0x20) + 0x10
    }

    /// A heap string object; returns its address (text after the header).
    pub fn string(&mut self, s: &str) -> u64 {
        let obj = self.heap_alloc(self.text as usize + s.len() + 1);
        let t = obj + self.text;
        self.bytes_at(t, s.len()).copy_from_slice(s.as_bytes());
        obj
    }

    /// A bare heap word holding `v`.
    pub fn add_word(&mut self, v: u64) {
        let at = self.heap_alloc(8);
        self.w64(at, v);
    }

    /// Like `add_object`, for an object that is `size` bytes past its person slot.
    pub fn add_big_object(&mut self, vt: u64, size: usize) -> u64 {
        let off = self.class_offsets[&vt];
        let o = self.heap_alloc(off as usize + size);
        let p = o + off;
        self.w64(p, vt);
        p
    }

    /// An object of class `vt` with nothing else in it. Returns its slot.
    pub fn add_object(&mut self, vt: u64) -> u64 {
        let off = self.class_offsets[&vt];
        let o = self.heap_alloc(off as usize + 0x200);
        let p = o + off;
        self.w64(p, vt);
        p
    }

    /// A person of `kind` (layout class_offsets key). Returns its slot `p`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_person(&mut self, kind: &str, vt: u64, uid: u32, ca: u16, pa: u16, first: &str, last: &str) -> u64 {
        let section = if kind.starts_with("player") { "player" } else { "staff" };
        let off = self.layout.class_offset(kind).unwrap().get();
        assert_eq!(off, self.class_offsets[&vt]);
        let o = self.heap_alloc(off as usize + 0x200);
        let p = o + off;
        self.w64(p, vt);
        let f = |l: &Layout, s: &str, n: &str| l.field(s, n).unwrap().offset.get();
        let (uid_off, ca_off, pa_off) = (
            f(&self.layout, "object", "unique_id"),
            f(&self.layout, section, "current_ability"),
            f(&self.layout, section, "potential_ability"),
        );
        self.w32(p + uid_off, uid);
        self.w16(o + ca_off, ca);
        self.w16(o + pa_off, pa);
        for (field, text) in [("first_name", first), ("last_name", last)] {
            let at = p + f(&self.layout, "person", field);
            self.nested_string(at, text);
        }
        p
    }

    /// A club with `n` teams that point back to it. Returns the club slot.
    pub fn add_club(&mut self, club_vt: u64, team_vt: u64, name: &str, n: usize) -> u64 {
        let f = |l: &Layout, s: &str, n: &str| l.field(s, n).unwrap().offset.get();
        let c = self.add_object(club_vt);
        let vec = self.heap_alloc(n * 8);
        for i in 0..n {
            let t = self.add_object(team_vt);
            let team_club = f(&self.layout, "team", "club");
            self.w64(t + team_club, c);
            self.w64(vec + (i as u64) * 8, t);
        }
        let (tb, te, nm) = (
            f(&self.layout, "club", "teams_begin"),
            f(&self.layout, "club", "teams_end"),
            f(&self.layout, "club", "name"),
        );
        self.w64(c + tb, vec);
        self.w64(c + te, vec + (n as u64) * 8);
        let s = self.string(name);
        self.w64(c + nm, s);
        c
    }

    pub fn build(&self) -> (FakeMemory, Range<u64>) {
        let image_region = Region {
            base: MODULE_BASE,
            size: 0,
            committed: true,
            private: false,
            readable: true,
            writable: false,
            guard: false,
        };
        let mem = FakeMemory::new()
            .with_region_attrs(image_region, self.image.clone())
            .with_region(HEAP_BASE, self.heap.clone())
            .with_module(Module {
                name: "game_plugin.dll".into(),
                path: "game_plugin.dll".into(),
                base: MODULE_BASE,
                size: MODULE_SIZE as u64,
            });
        (mem, MODULE_BASE..MODULE_BASE + MODULE_SIZE as u64)
    }
}
