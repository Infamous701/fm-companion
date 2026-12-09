//! Loads and validates game layout files.
//!
//! A layout file names every field the scanner reads, with its offset and type, for one game
//! version. Offsets live only in these files, never in Rust code. A layout can `extends` another
//! and list only what changed; the loader deep-merges it over its parent.

mod error;
mod merge;
mod offset;
mod tactic;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Map, Value};

pub use error::{LayoutError, Result};
pub use offset::Offset;
pub use tactic::TacticFormat;

/// The only layout schema version this build understands.
pub const SCHEMA_VERSION: u64 = 1;

/// The fixed list of field types the scanner knows how to decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FieldType {
    U8,
    U16,
    U32,
    /// A 64-bit integer, used as a set of named flag bits (`bits`).
    U64,
    /// A signed 32-bit integer (money, which can be negative).
    I32,
    /// A 32-bit IEEE 754 floating-point number (e.g. xG, xA).
    F32,
    Pointer,
    FmDate,
    NestedString,
    IndirectString,
    /// Consecutive `u8` values, one per entry of a key list.
    U8Block,
    /// `u8` values at named offsets, stored on a 0-100 scale and shown divided by five (attributes).
    U8BlockX5,
    /// `u8` values at named offsets, stored exactly as shown (e.g. staff tactical attributes).
    U8Map,
}

impl FieldType {
    pub fn parse(s: &str) -> Option<FieldType> {
        Some(match s {
            "u8" => FieldType::U8,
            "u16" => FieldType::U16,
            "u32" => FieldType::U32,
            "u64" => FieldType::U64,
            "i32" => FieldType::I32,
            "f32" => FieldType::F32,
            "pointer" => FieldType::Pointer,
            "fm_date" => FieldType::FmDate,
            "nested_string" => FieldType::NestedString,
            "indirect_string" => FieldType::IndirectString,
            "u8_block" => FieldType::U8Block,
            "u8_block_x5" => FieldType::U8BlockX5,
            "u8_map" => FieldType::U8Map,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            FieldType::U8 => "u8",
            FieldType::U16 => "u16",
            FieldType::U32 => "u32",
            FieldType::U64 => "u64",
            FieldType::I32 => "i32",
            FieldType::F32 => "f32",
            FieldType::Pointer => "pointer",
            FieldType::FmDate => "fm_date",
            FieldType::NestedString => "nested_string",
            FieldType::IndirectString => "indirect_string",
            FieldType::U8Block => "u8_block",
            FieldType::U8BlockX5 => "u8_block_x5",
            FieldType::U8Map => "u8_map",
        }
    }

    /// Bit width for plain integer types; `None` for everything else.
    fn int_bits(self) -> Option<u32> {
        match self {
            FieldType::U8 => Some(8),
            FieldType::U16 => Some(16),
            FieldType::U32 | FieldType::I32 => Some(32),
            FieldType::U64 => Some(64),
            _ => None,
        }
    }
}

/// Entry names of a block field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keys {
    /// `u8_block`: entry `i` is at `offset + i`.
    List(Vec<String>),
    /// `u8_block_x5`: each entry at `offset + its own offset`.
    Map(BTreeMap<String, Offset>),
}

/// One field read from game memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub offset: Offset,
    pub ty: FieldType,
    /// `false` when the layout marks the field as unverified. Defaults to `true`.
    pub verified: bool,
    pub keys: Option<Keys>,
    /// Keys of a block field that are still unverified although the field itself is. Sorted.
    pub unverified_keys: Vec<String>,
    /// Named bit indices inside an integer field (flags).
    pub bits: Option<BTreeMap<String, u8>>,
    pub length: Option<u32>,
    /// Properties this crate doesn't interpret yet (e.g. `female_bit`), kept as written.
    pub extra: BTreeMap<String, Value>,
}

/// A fully resolved layout (any `extends` chain already merged in).
#[derive(Debug, Clone)]
pub struct Layout {
    pub schema: u64,
    pub id: String,
    pub game: String,
    pub module: String,
    pub module_version: String,
    pub source: Option<String>,
    pub class_offsets: BTreeMap<String, Offset>,
    /// Compiler and engine conventions (RTTI locator, string header) used to recognise objects.
    pub abi: BTreeMap<String, Offset>,
    /// RTTI type name per kind (player, staff, club, ...). Empty when the layout has none.
    pub class_names: BTreeMap<String, String>,
    /// Field groups by section name (`object`, `person`, `contract`, `player`, ...).
    pub sections: BTreeMap<String, BTreeMap<String, Field>>,
    /// Non-fatal problems found while loading, such as a block with no keys mapped yet.
    pub warnings: Vec<String>,
    /// The layout's `save_file` block (how to read things out of a save file, which is not game memory), notes
    /// removed. Free-form data for the `fm-save` crate.
    save_file: Option<Value>,
    version: Vec<u64>,
}

impl Layout {
    /// The `save_file` block: the format of the game's save files (see `docs/tactics.md`), if the layout has one.
    pub fn save_file(&self) -> Option<&Value> {
        self.save_file.as_ref()
    }

    pub fn section(&self, section: &str) -> Option<&BTreeMap<String, Field>> {
        self.sections.get(section)
    }

    pub fn field(&self, section: &str, field: &str) -> Result<&Field> {
        self.sections
            .get(section)
            .and_then(|s| s.get(field))
            .ok_or_else(|| LayoutError::NoField {
                id: self.id.clone(),
                section: section.into(),
                field: field.into(),
            })
    }

    pub fn class_offset(&self, name: &str) -> Result<Offset> {
        self.class_offsets
            .get(name)
            .copied()
            .ok_or_else(|| LayoutError::NoClassOffset {
                id: self.id.clone(),
                name: name.into(),
            })
    }

    pub fn class_name(&self, name: &str) -> Option<&str> {
        self.class_names.get(name).map(String::as_str)
    }

    pub fn abi(&self, name: &str) -> Result<Offset> {
        self.abi.get(name).copied().ok_or_else(|| LayoutError::NoAbi {
            id: self.id.clone(),
            name: name.into(),
        })
    }

    /// What is still unverified: `section.field` for every field marked `"verified": false`, and
    /// `section.field.key` for each listed `unverified_keys` entry (of any field: on an unverified field they mark
    /// the keys that are weaker still, such as a name that is only a guess).
    pub fn unverified_fields(&self) -> Vec<String> {
        self.sections
            .iter()
            .flat_map(|(s, fields)| {
                fields.iter().flat_map(move |(name, f)| {
                    let whole = (!f.verified).then(|| format!("{s}.{name}"));
                    whole.into_iter().chain(f.unverified_keys.iter().map(move |k| format!("{s}.{name}.{k}")))
                })
            })
            .collect()
    }
}

/// The result of matching a module file version against the loaded layouts.
#[derive(Debug, Clone, Copy)]
pub enum Selection<'a> {
    /// The layout's `module_version` is a prefix of the file version.
    Exact(&'a Layout),
    /// No exact match; this is the closest layout and any scan with it is unverified.
    Nearest(&'a Layout),
}

impl<'a> Selection<'a> {
    pub fn layout(&self) -> &'a Layout {
        match *self {
            Selection::Exact(l) | Selection::Nearest(l) => l,
        }
    }

    pub fn is_exact(&self) -> bool {
        matches!(self, Selection::Exact(_))
    }
}

/// All layouts from one directory, resolved and validated.
#[derive(Debug, Clone)]
pub struct LayoutSet {
    layouts: BTreeMap<String, Layout>,
}

/// Every `layouts/*.json` of the repository at build time, as `(file name, json text)`.
const BUILTIN: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/builtin_layouts.rs"));

impl LayoutSet {
    /// The layouts built into this binary (every `layouts/*.json` of the repository when it was
    /// built), so an installed app needs no layouts folder.
    pub fn builtin() -> Result<LayoutSet> {
        LayoutSet::from_sources(BUILTIN.iter().map(|(name, text)| (format!("built-in {name}"), *text)))
    }

    /// The layouts in `dir` when one is given (a development folder or `FM_LAYOUTS`), else the
    /// built-in ones.
    pub fn load(dir: Option<&Path>) -> Result<LayoutSet> {
        match dir {
            Some(d) => LayoutSet::load_dir(d),
            None => LayoutSet::builtin(),
        }
    }

    /// Loads every `*.json` file in `dir` (not recursive).
    pub fn load_dir(dir: impl AsRef<Path>) -> Result<LayoutSet> {
        let dir = dir.as_ref();
        let io_err = |source| LayoutError::Io {
            path: dir.to_path_buf(),
            source,
        };
        let mut paths = Vec::new();
        for entry in std::fs::read_dir(dir).map_err(io_err)? {
            let path = entry.map_err(io_err)?.path();
            if path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
                paths.push(path);
            }
        }
        paths.sort();
        if paths.is_empty() {
            return Err(LayoutError::Empty(dir.display().to_string()));
        }
        let mut sources = Vec::with_capacity(paths.len());
        for path in paths {
            let text = std::fs::read_to_string(&path).map_err(|source| LayoutError::Io {
                path: path.clone(),
                source,
            })?;
            sources.push((path.display().to_string(), text));
        }
        LayoutSet::from_sources(sources)
    }

    /// Builds a set from `(name, json_text)` pairs. `name` is only used in error messages.
    pub fn from_sources<I, N, S>(sources: I) -> Result<LayoutSet>
    where
        I: IntoIterator<Item = (N, S)>,
        N: Into<String>,
        S: AsRef<str>,
    {
        // Parse, and index by id.
        let mut raw: BTreeMap<String, (String, Value)> = BTreeMap::new();
        for (name, text) in sources {
            let name = name.into();
            let value: Value = serde_json::from_str(text.as_ref()).map_err(|source| {
                LayoutError::Json {
                    name: name.clone(),
                    source,
                }
            })?;
            let id = value
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| LayoutError::Invalid {
                    id: name.clone(),
                    at: "id".into(),
                    msg: "missing, or not a string".into(),
                })?
                .to_string();
            if let Some((first, _)) = raw.get(&id) {
                return Err(LayoutError::DuplicateId {
                    id,
                    first: first.clone(),
                    second: name,
                });
            }
            raw.insert(id, (name, value));
        }
        if raw.is_empty() {
            return Err(LayoutError::Empty("the given sources".into()));
        }

        // Resolve `extends`, then convert and validate.
        let mut resolved = BTreeMap::new();
        let mut layouts = BTreeMap::new();
        for id in raw.keys() {
            let merged = resolve(id, &raw, &mut resolved, &mut Vec::new())?;
            layouts.insert(id.clone(), build_layout(id, merged)?);
        }

        // Two layouts for the same module version would make selection ambiguous.
        let mut seen: BTreeMap<&[u64], &str> = BTreeMap::new();
        for layout in layouts.values() {
            if let Some(first) = seen.insert(&layout.version, &layout.id) {
                return Err(LayoutError::DuplicateVersion {
                    version: layout.module_version.clone(),
                    first: first.into(),
                    second: layout.id.clone(),
                });
            }
        }

        Ok(LayoutSet { layouts })
    }

    pub fn get(&self, id: &str) -> Option<&Layout> {
        self.layouts.get(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Layout> {
        self.layouts.values()
    }

    pub fn len(&self) -> usize {
        self.layouts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.layouts.is_empty()
    }

    /// Picks the layout for a module file version such as `"27.0.0.2493426"`.
    ///
    /// Exact: the layout's `module_version` matches the start of the file version on dot
    /// boundaries (the longest such match wins). Otherwise Nearest: the highest layout with the
    /// same major version that is not newer than the file, or failing that the highest overall.
    pub fn select(&self, file_version: &str) -> Result<Selection<'_>> {
        let fv = parse_version(file_version)
            .ok_or_else(|| LayoutError::BadVersion(file_version.into()))?;

        if let Some(l) = self
            .layouts
            .values()
            .filter(|l| fv.starts_with(&l.version))
            .max_by_key(|l| l.version.len())
        {
            return Ok(Selection::Exact(l));
        }

        let same_major_not_newer = self
            .layouts
            .values()
            .filter(|l| l.version[0] == fv[0] && l.version.as_slice() <= fv.as_slice())
            .max_by(|a, b| a.version.cmp(&b.version));
        let nearest = same_major_not_newer
            .or_else(|| self.layouts.values().max_by(|a, b| a.version.cmp(&b.version)))
            .expect("a LayoutSet is never empty");
        Ok(Selection::Nearest(nearest))
    }
}

fn parse_version(s: &str) -> Option<Vec<u64>> {
    let parts: Option<Vec<u64>> = s
        .split('.')
        .map(|p| {
            if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) {
                p.parse().ok()
            } else {
                None
            }
        })
        .collect();
    parts.filter(|v| !v.is_empty())
}

/// Returns the layout `id` with its `extends` chain merged in, and `extends` removed.
fn resolve(
    id: &str,
    raw: &BTreeMap<String, (String, Value)>,
    done: &mut BTreeMap<String, Value>,
    stack: &mut Vec<String>,
) -> Result<Value> {
    if let Some(v) = done.get(id) {
        return Ok(v.clone());
    }
    if let Some(pos) = stack.iter().position(|s| s == id) {
        let mut chain = stack[pos..].to_vec();
        chain.push(id.to_string());
        return Err(LayoutError::Cycle {
            chain: chain.join(" -> "),
        });
    }

    let mut own = raw[id].1.clone();
    let obj = own.as_object_mut().ok_or_else(|| LayoutError::Invalid {
        id: id.into(),
        at: "(top level)".into(),
        msg: "a layout must be a JSON object".into(),
    })?;
    let merged = match obj.remove("extends") {
        None => own,
        Some(Value::String(parent)) => {
            if !raw.contains_key(&parent) {
                return Err(LayoutError::MissingParent {
                    id: id.into(),
                    parent,
                });
            }
            stack.push(id.to_string());
            let mut base = resolve(&parent, raw, done, stack)?;
            stack.pop();
            merge::deep_merge(&mut base, own);
            base
        }
        Some(_) => {
            return Err(LayoutError::Invalid {
                id: id.into(),
                at: "extends".into(),
                msg: "must be a string (a layout id)".into(),
            })
        }
    };
    done.insert(id.to_string(), merged.clone());
    Ok(merged)
}

fn invalid(id: &str, at: impl Into<String>, msg: impl Into<String>) -> LayoutError {
    LayoutError::Invalid {
        id: id.into(),
        at: at.into(),
        msg: msg.into(),
    }
}

fn is_note(key: &str) -> bool {
    key.starts_with('_')
}

fn required_str(id: &str, obj: &Map<String, Value>, key: &str) -> Result<String> {
    match obj.get(key) {
        Some(Value::String(s)) if !s.is_empty() => Ok(s.clone()),
        Some(_) => Err(invalid(id, key, "must be a non-empty string")),
        None => Err(invalid(id, key, "missing")),
    }
}

fn parse_offset(id: &str, at: &str, v: &Value) -> Result<Offset> {
    v.as_str()
        .and_then(Offset::parse)
        .ok_or_else(|| invalid(id, at, format!("offset must be a hex string like \"0x1A\", got {v}")))
}

fn build_layout(id: &str, value: Value) -> Result<Layout> {
    let obj = value
        .as_object()
        .ok_or_else(|| invalid(id, "(top level)", "a layout must be a JSON object"))?;

    let schema = obj
        .get("schema")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid(id, "schema", "missing, or not a number"))?;
    if schema != SCHEMA_VERSION {
        return Err(invalid(
            id,
            "schema",
            format!("unsupported schema {schema}; this build understands schema {SCHEMA_VERSION}"),
        ));
    }
    let game = required_str(id, obj, "game")?;
    let module = required_str(id, obj, "module")?;
    let module_version = required_str(id, obj, "module_version")?;
    let version = parse_version(&module_version).ok_or_else(|| {
        invalid(id, "module_version", "must be dot-separated numbers like \"27.0\"")
    })?;
    let source = match obj.get("source") {
        None => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => return Err(invalid(id, "source", "must be a string")),
    };

    let mut class_offsets = BTreeMap::new();
    let mut abi = BTreeMap::new();
    let mut class_names = BTreeMap::new();
    let mut sections = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut save_file = None;

    for (key, val) in obj {
        match key.as_str() {
            "schema" | "id" | "game" | "module" | "module_version" | "source" => {}
            k if is_note(k) => {}
            "save_file" => {
                let map = val.as_object().ok_or_else(|| invalid(id, "save_file", "must be an object"))?;
                save_file = Some(Value::Object(map.iter().filter(|(k, _)| !is_note(k)).map(|(k, v)| (k.clone(), v.clone())).collect()));
            }
            "class_offsets" | "abi" => {
                let target = if key == "abi" { &mut abi } else { &mut class_offsets };
                let map = val
                    .as_object()
                    .ok_or_else(|| invalid(id, key.as_str(), "must be an object of name: offset"))?;
                for (name, v) in map.iter().filter(|(k, _)| !is_note(k)) {
                    let at = format!("{key}.{name}");
                    target.insert(name.clone(), parse_offset(id, &at, v)?);
                }
            }
            "class_names" => {
                let map = val
                    .as_object()
                    .ok_or_else(|| invalid(id, "class_names", "must be an object of kind: type name"))?;
                for (kind, v) in map.iter().filter(|(k, _)| !is_note(k)) {
                    match v.as_str() {
                        Some(s) if !s.is_empty() => {
                            class_names.insert(kind.clone(), s.to_string());
                        }
                        _ => {
                            return Err(invalid(
                                id,
                                format!("class_names.{kind}"),
                                "must be a non-empty string",
                            ))
                        }
                    }
                }
            }
            section => {
                let map = val.as_object().ok_or_else(|| {
                    invalid(id, section, "unexpected top-level value; sections must be objects")
                })?;
                let mut fields = BTreeMap::new();
                for (name, fval) in map.iter().filter(|(k, _)| !is_note(k)) {
                    let at = format!("{section}.{name}");
                    fields.insert(name.clone(), build_field(id, &at, fval, &mut warnings)?);
                }
                sections.insert(section.to_string(), fields);
            }
        }
    }

    Ok(Layout {
        schema,
        id: id.to_string(),
        game,
        module,
        module_version,
        source,
        class_offsets,
        abi,
        class_names,
        sections,
        warnings,
        save_file,
        version,
    })
}

fn build_field(id: &str, at: &str, value: &Value, warnings: &mut Vec<String>) -> Result<Field> {
    let obj = value
        .as_object()
        .ok_or_else(|| invalid(id, at, "a field must be an object with offset and type"))?;

    let offset = parse_offset(id, at, obj.get("offset").unwrap_or(&Value::Null))?;
    let ty_str = obj
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(id, at, "type missing, or not a string"))?;
    let ty = FieldType::parse(ty_str)
        .ok_or_else(|| invalid(id, at, format!("unknown field type '{ty_str}'")))?;

    let verified = match obj.get("verified") {
        None => true,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err(invalid(id, at, "verified must be true or false")),
    };

    let length = match obj.get("length") {
        None => None,
        Some(v) => Some(
            v.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(|| invalid(id, at, "length must be a non-negative integer"))?,
        ),
    };

    let keys = build_keys(id, at, ty, obj.get("keys"), warnings)?;

    let unverified_keys = match obj.get("unverified_keys") {
        None => Vec::new(),
        Some(v) => {
            let list = v
                .as_array()
                .ok_or_else(|| invalid(id, at, "unverified_keys must be a list of key names"))?;
            let mut out = Vec::new();
            for k in list {
                let name = k
                    .as_str()
                    .ok_or_else(|| invalid(id, at, "unverified_keys must be strings"))?;
                // a key is a named byte or element of the field, or (for a flags field) a named bit
                let known = match &keys {
                    Some(Keys::Map(m)) => m.contains_key(name),
                    Some(Keys::List(l)) => l.iter().any(|x| x == name),
                    None => false,
                } || obj.get("bits").and_then(Value::as_object).is_some_and(|b| b.contains_key(name));
                if !known {
                    return Err(invalid(
                        id,
                        at,
                        format!("unverified key '{name}' is not one of the field's keys or bits"),
                    ));
                }
                out.push(name.to_string());
            }
            out.sort();
            out.dedup();
            out
        }
    };

    let bits = match obj.get("bits") {
        None => None,
        Some(v) => {
            let width = ty
                .int_bits()
                .ok_or_else(|| invalid(id, at, format!("bits are not allowed on type {}", ty.as_str())))?;
            let map = v
                .as_object()
                .ok_or_else(|| invalid(id, at, "bits must be an object of name: bit index"))?;
            let mut out = BTreeMap::new();
            for (name, b) in map.iter().filter(|(k, _)| !is_note(k)) {
                let bit = b
                    .as_u64()
                    .filter(|&b| b < u64::from(width))
                    .ok_or_else(|| {
                        invalid(id, at, format!("bit '{name}' must be an integer 0..{}", width - 1))
                    })?;
                out.insert(name.clone(), bit as u8);
            }
            Some(out)
        }
    };

    let extra = obj
        .iter()
        .filter(|(k, _)| {
            !is_note(k)
                && !matches!(
                    k.as_str(),
                    "offset" | "type" | "verified" | "length" | "keys" | "bits" | "unverified_keys"
                )
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    Ok(Field {
        offset,
        ty,
        verified,
        keys,
        unverified_keys,
        bits,
        length,
        extra,
    })
}

fn build_keys(
    id: &str,
    at: &str,
    ty: FieldType,
    keys: Option<&Value>,
    warnings: &mut Vec<String>,
) -> Result<Option<Keys>> {
    match ty {
        FieldType::U8Block => {
            let list = keys
                .and_then(Value::as_array)
                .ok_or_else(|| invalid(id, at, "u8_block needs keys: a list of names"))?;
            if list.is_empty() {
                return Err(invalid(id, at, "u8_block keys list is empty"));
            }
            let mut names = Vec::with_capacity(list.len());
            let mut seen = BTreeSet::new();
            for k in list {
                let name = k
                    .as_str()
                    .ok_or_else(|| invalid(id, at, "u8_block keys must be strings"))?;
                if !seen.insert(name) {
                    return Err(invalid(id, at, format!("duplicate key '{name}'")));
                }
                names.push(name.to_string());
            }
            Ok(Some(Keys::List(names)))
        }
        FieldType::U8BlockX5 | FieldType::U8Map => {
            let map = keys.and_then(Value::as_object).ok_or_else(|| {
                invalid(id, at, format!("{} needs keys: an object of name: offset", ty.as_str()))
            })?;
            let mut out = BTreeMap::new();
            let mut by_offset: BTreeMap<Offset, &str> = BTreeMap::new();
            for (name, v) in map.iter().filter(|(k, _)| !is_note(k)) {
                let off = parse_offset(id, &format!("{at}.keys.{name}"), v)?;
                if let Some(other) = by_offset.insert(off, name) {
                    return Err(invalid(
                        id,
                        at,
                        format!("keys '{other}' and '{name}' share offset {off}"),
                    ));
                }
                out.insert(name.clone(), off);
            }
            if out.is_empty() {
                warnings.push(format!("{at}: no keys mapped yet; nothing will be read from it"));
            }
            Ok(Some(Keys::Map(out)))
        }
        _ => match keys {
            None => Ok(None),
            Some(_) => Err(invalid(
                id,
                at,
                format!("keys are only allowed on u8_block, u8_block_x5 and u8_map, not {}", ty.as_str()),
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::parse_version;

    #[test]
    fn versions() {
        assert_eq!(parse_version("27.0"), Some(vec![27, 0]));
        assert_eq!(parse_version("27.0.0.2493426"), Some(vec![27, 0, 0, 2493426]));
        assert_eq!(parse_version(""), None);
        assert_eq!(parse_version("27."), None);
        assert_eq!(parse_version("27.x"), None);
    }

    #[test]
    fn the_built_in_layouts_are_the_repository_folder() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../layouts");
        let built_in = super::LayoutSet::builtin().unwrap();
        let on_disk = super::LayoutSet::load_dir(dir).unwrap();
        let ids = |s: &super::LayoutSet| s.iter().map(|l| l.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&built_in), ids(&on_disk));
        assert!(ids(&built_in).iter().any(|id| id == "fm27-27.1"));
        assert_eq!(ids(&super::LayoutSet::load(None).unwrap()), ids(&on_disk));
    }
}
