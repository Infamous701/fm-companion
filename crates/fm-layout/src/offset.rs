use std::fmt;

/// A byte offset taken from a layout file. Layout files write offsets as hex strings ("0x15F").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Offset(pub u64);

impl Offset {
    /// Parses a `"0x…"` hex string. Anything else (decimal, missing prefix, empty) is rejected,
    /// so a typo in a layout file is caught instead of silently becoming a different number.
    pub fn parse(s: &str) -> Option<Offset> {
        let digits = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))?;
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        u64::from_str_radix(digits, 16).ok().map(Offset)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for Offset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:X}", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Offset;

    #[test]
    fn parses_hex() {
        assert_eq!(Offset::parse("0x0"), Some(Offset(0)));
        assert_eq!(Offset::parse("0x15F"), Some(Offset(0x15F)));
        assert_eq!(Offset::parse("0xabc"), Some(Offset(0xABC)));
        assert_eq!(Offset::parse("0X10"), Some(Offset(0x10)));
    }

    #[test]
    fn rejects_non_hex() {
        for bad in ["", "0x", "15F", "0x15G", "0x-1", " 0x10", "0x10 ", "0x1_0"] {
            assert_eq!(Offset::parse(bad), None, "{bad:?} should be rejected");
        }
    }

    #[test]
    fn displays_as_hex() {
        assert_eq!(Offset(0x264).to_string(), "0x264");
    }
}
