//! Parsing a pasted asset list: one asset per line, optionally with a target.
//!
//! Accepted line shapes (blank lines are skipped):
//! * `punch_01`
//! * `punch_01<Tab>-14`, `punch_01,-14` or `punch_01;-14` (spreadsheet or CSV paste)
//! * `punch_01<Tab>-14 LUFS`
//!
//! The target is only split off when the last field parses as a number, so a name
//! that itself contains a comma stays whole. Names are validated by the domain when
//! the assets are added; this only splits the text.
use super::format;

#[derive(Debug, Clone, PartialEq)]
pub struct PastedAsset {
    /// 1-based line number in the pasted text, for error messages.
    pub line: usize,
    pub name: String,
    pub target: Option<f64>,
}

pub fn parse_asset_list(text: &str) -> Vec<PastedAsset> {
    text.lines()
        .enumerate()
        .filter_map(|(i, raw)| {
            let line = raw.trim();
            if line.is_empty() {
                return None;
            }
            let split = line
                .rfind(['\t', ',', ';'])
                .map(|at| (line[..at].trim(), line[at + 1..].trim()))
                .and_then(|(name, last)| {
                    format::parse_number(last)
                        .ok()
                        .filter(|_| !name.is_empty())
                        .map(|v| (name.to_string(), Some(v)))
                });
            let (name, target) = split.unwrap_or_else(|| (line.to_string(), None));
            Some(PastedAsset {
                line: i + 1,
                name,
                target,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(line: usize, name: &str, target: Option<f64>) -> PastedAsset {
        PastedAsset {
            line,
            name: name.into(),
            target,
        }
    }

    #[test]
    fn names_and_optional_targets() {
        let text = "punch_01\n\npunch_02\t-14\nwhoosh, -18 LUFS\nfoley;-23\n";
        assert_eq!(
            parse_asset_list(text),
            vec![
                p(1, "punch_01", None),
                p(3, "punch_02", Some(-14.0)),
                p(4, "whoosh", Some(-18.0)),
                p(5, "foley", Some(-23.0)),
            ]
        );
    }

    #[test]
    fn a_comma_in_a_name_is_kept_when_no_number_follows() {
        assert_eq!(
            parse_asset_list("door, wooden"),
            vec![p(1, "door, wooden", None)]
        );
    }

    #[test]
    fn crlf_and_padding() {
        assert_eq!(
            parse_asset_list("  a  \r\n b\t-16 \r\n"),
            vec![p(1, "a", None), p(2, "b", Some(-16.0))]
        );
    }
}
