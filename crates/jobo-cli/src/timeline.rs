//! Writing a timeline (Rule 6.13): times in milliseconds.

/// A time in µs as a timeline writes it: whole milliseconds without a
/// fraction (`120`), otherwise up to three fraction digits with trailing
/// zeros dropped (`25.001`, `0.5`).
pub fn ms(micros: u64) -> String {
    let (whole, frac) = (micros / 1_000, micros % 1_000);
    if frac == 0 {
        return whole.to_string();
    }
    let digits = format!("{frac:03}");
    format!("{whole}.{}", digits.trim_end_matches('0'))
}

#[cfg(test)]
mod tests {
    use super::ms;

    #[test]
    fn times_in_milliseconds() {
        assert_eq!(ms(0), "0");
        assert_eq!(ms(500), "0.5");
        assert_eq!(ms(120_000), "120");
        assert_eq!(ms(25_001), "25.001");
        assert_eq!(ms(1_500), "1.5");
    }
}
