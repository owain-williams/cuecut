//! Display formatting helpers.

/// `12.345 s`
pub fn seconds(v: f64) -> String {
    format!("{v:.3} s")
}

/// `-16.0 LUFS`, `-inf` for silence.
pub fn lufs(v: f64) -> String {
    if v.is_finite() {
        format!("{v:.1}")
    } else {
        "-inf".to_string()
    }
}

/// `+3.20 dB`
pub fn db(v: f64) -> String {
    format!("{v:+.2}")
}

/// Parse a user-typed LUFS number. Accepts an optional trailing "LUFS" and a
/// comma decimal separator. Range checking is the domain's job (`Lufs::new`).
pub fn parse_number(raw: &str) -> Result<f64, String> {
    let t = raw.trim();
    let t = t
        .strip_suffix("LUFS")
        .or_else(|| t.strip_suffix("lufs"))
        .unwrap_or(t)
        .trim();
    t.replace(',', ".")
        .parse::<f64>()
        .map_err(|_| "Enter a number, like -16.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_numbers() {
        assert_eq!(parse_number(" -16 "), Ok(-16.0));
        assert_eq!(parse_number("-23,5 LUFS"), Ok(-23.5));
        assert!(parse_number("loud").is_err());
        assert!(parse_number("").is_err());
    }

    #[test]
    fn formats() {
        assert_eq!(lufs(f64::NEG_INFINITY), "-inf");
        assert_eq!(lufs(-16.04), "-16.0");
        assert_eq!(db(3.2), "+3.20");
        assert_eq!(seconds(1.5), "1.500 s");
    }
}
