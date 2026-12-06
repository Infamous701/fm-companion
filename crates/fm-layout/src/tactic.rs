//! Tactic bit-decoding tables loaded from a layout file's `save_file.tactic` block.
//!
//! Used when decoding tactics read from game memory: position bit -> position code (`GK`..`ST`),
//! role bit -> role name, mentality code -> mentality name, and team instruction bit -> name.

use std::collections::HashMap;

use serde_json::Value;

use crate::Layout;

/// Tactic position, role, mentality, and team-instruction decoding tables from a layout file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TacticFormat {
    slots: usize,
    position_bits: Vec<String>,
    role_ignore_mask: u64,
    role_bits: HashMap<u32, String>,
    mentality_names: HashMap<u8, String>,
    instruction_bits: HashMap<u32, String>,
}

impl TacticFormat {
    /// The tactic format a layout describes; `None` when the layout has no tactic block or it is incomplete.
    pub fn from_layout(layout: &Layout) -> Option<TacticFormat> {
        TacticFormat::from_value(layout.save_file()?.get("tactic")?)
    }

    pub fn from_value(v: &Value) -> Option<TacticFormat> {
        let slots = v.get("slots")?.as_u64()? as usize;
        let position_bits: Vec<String> = v
            .get("position_bits")?
            .as_array()?
            .iter()
            .map(|p| p.as_str().map(String::from))
            .collect::<Option<_>>()?;
        let role_ignore_mask = v
            .get("role_ignore_bits")
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_u64())
                    .filter(|&b| b < 64)
                    .fold(0u64, |m, b| m | (1u64 << b))
            })
            .unwrap_or(0);
        let role_bits: HashMap<u32, String> = v
            .get("role_bits")
            .and_then(|o| o.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, val)| Some((k.parse::<u32>().ok().filter(|&b| b < 64)?, val.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let mentality_names: HashMap<u8, String> = v
            .get("mentality_names")
            .and_then(|o| o.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, val)| Some((k.parse::<u8>().ok()?, val.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let instruction_bits: HashMap<u32, String> = v
            .get("instruction_bits")
            .and_then(|o| o.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, val)| Some((k.parse::<u32>().ok()?, val.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let sane = slots > 0 && !position_bits.is_empty() && position_bits.len() <= 16;
        sane.then_some(TacticFormat {
            slots,
            position_bits,
            role_ignore_mask,
            role_bits,
            mentality_names,
            instruction_bits,
        })
    }

    /// Slots in one tactic (11).
    pub fn slots(&self) -> usize {
        self.slots
    }

    /// The position names, by bit of the position word.
    pub fn position_names(&self) -> &[String] {
        &self.position_bits
    }

    /// The bits of a role bitfield that are not the role (the duty or tier bits).
    pub fn role_ignore_mask(&self) -> u64 {
        self.role_ignore_mask
    }

    /// All `(bit, role_name)` mappings in this format.
    pub fn role_bits(&self) -> &HashMap<u32, String> {
        &self.role_bits
    }

    /// The bit index for a role name in this format, if the layout maps it.
    pub fn role_bit(&self, role: &str) -> Option<u32> {
        self.role_bits.iter().find_map(|(&bit, name)| (name == role).then_some(bit))
    }

    /// The position a position word names (one bit set, `GK`..`ST`), or `None`.
    pub fn position_name(&self, word: u64) -> Option<&str> {
        (word.count_ones() == 1)
            .then(|| self.position_bits.get(word.trailing_zeros() as usize))
            .flatten()
            .map(String::as_str)
    }

    /// The role a 64-bit role word names (one role bit once the duty bits are ignored), or `None`.
    pub fn role_name(&self, word: u64) -> Option<&str> {
        let mask = word & !self.role_ignore_mask;
        (mask.count_ones() == 1)
            .then(|| self.role_bits.get(&mask.trailing_zeros()))
            .flatten()
            .map(String::as_str)
    }

    /// Team mentality name for a raw code, if mapped.
    pub fn mentality_name(&self, code: u8) -> Option<&str> {
        self.mentality_names.get(&code).map(String::as_str)
    }

    /// The team instructions set in an instruction bitfield, in bit order. Bits the layout does not name are skipped.
    pub fn instruction_names(&self, bits: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        for (byte_idx, &byte) in bits.iter().enumerate() {
            if byte == 0 {
                continue;
            }
            for bit in 0..8u32 {
                if (byte & (1u8 << bit)) != 0 {
                    let index = (byte_idx as u32) * 8 + bit;
                    if let Some(name) = self.instruction_bits.get(&index) {
                        out.push(name.clone());
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn decodes_positions_roles_and_instructions() {
        let fmt = TacticFormat::from_value(&json!({
            "slots": 11,
            "position_bits": ["GK", "DC", "ST"],
            "role_ignore_bits": [0, 1],
            "role_bits": { "4": "Ball-Playing Goalkeeper", "10": "Centre Forward" },
            "mentality_names": { "3": "Positive" },
            "instruction_bits": { "1": "High Press", "9": "Shorter Passing" }
        }))
        .unwrap();

        assert_eq!(fmt.slots(), 11);
        assert_eq!(fmt.position_name(1 << 0), Some("GK"));
        assert_eq!(fmt.position_name(1 << 2), Some("ST"));
        assert_eq!(fmt.position_name(0b11), None);
        assert_eq!(fmt.role_name((1 << 4) | 0b11), Some("Ball-Playing Goalkeeper"));
        assert_eq!(fmt.role_name(1 << 10), Some("Centre Forward"));
        assert_eq!(fmt.mentality_name(3), Some("Positive"));
        assert_eq!(fmt.instruction_names(&[0b0000_0010, 0b0000_0010]), vec!["High Press", "Shorter Passing"]);
    }
}
