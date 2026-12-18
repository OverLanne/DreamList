//! Limits use decimal megabytes. Only the explicit unlimited option means zero.
use super::*;

pub(super) const CUSTOM: usize = LIMITS.len();

pub(super) fn parse(input: &str) -> Option<u64> {
    let input = input.trim();
    let (whole, fraction) = input.split_once([',', '.']).unwrap_or((input, ""));
    if whole.is_empty()
        || fraction.len() > 2
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let mb = whole.parse::<u64>().ok()?.checked_mul(1_000_000)?;
    let part = fraction
        .bytes()
        .zip([100_000, 10_000])
        .map(|(b, scale)| u64::from(b - b'0') * scale)
        .sum();
    mb.checked_add(part).filter(|n| *n > 0)
}

pub(super) fn label(bytes: u64) -> String {
    let whole = bytes / 1_000_000;
    let hundredths = bytes % 1_000_000 / 10_000;
    if hundredths == 0 {
        format!("{whole} МБ")
    } else {
        format!("{whole},{hundredths:02} МБ")
    }
}

impl Wizard {
    pub(super) fn limit_bytes(&self) -> Option<u64> {
        if self.limit == CUSTOM {
            parse(&self.custom_limit)
        } else {
            LIMITS.get(self.limit).copied()
        }
    }

    // Keep manual settings while typing. Only the explicit suggestion changes quality.
    pub(super) fn suggested_profiles(&self, inv: &Inventory) -> Option<[usize; 2]> {
        if self.limit != CUSTOM {
            return PRESETS.get(self.limit).copied();
        }
        let budget = self.limit_bytes()?;
        if inv.sizes.iter().sum::<u64>() <= budget {
            return Some(PRESETS[0]);
        }
        let mut best = PRESETS[1];
        let mut smallest = u64::MAX;
        for profiles in PRESETS.into_iter().rev() {
            let size = self.estimate(inv, profiles).iter().sum::<u64>();
            if size <= budget {
                return Some(profiles);
            }
            if size < smallest {
                smallest = size;
                best = profiles;
            }
        }
        Some(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_limits_are_exact_and_never_silently_unlimited() {
        for input in [
            "",
            "0",
            "-10",
            "0,00",
            "2.501",
            "1e2",
            "1,2.3",
            "МБ",
            "18446744073710",
        ] {
            assert_eq!(parse(input), None, "{input}");
        }
        for input in [" 92,5 ", "92.50", "092,50"] {
            assert_eq!(parse(input), Some(92_500_000));
        }
        assert_eq!(parse("0,01"), Some(10_000));
        assert_eq!(label(92_500_000), "92,50 МБ");
    }
}
