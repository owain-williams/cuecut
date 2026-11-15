//! Marker selection: which of a MIDI file's markers the user wants sliced.
//!
//! A MIDI file may hold more markers than the project needs. The user checks an even
//! number of them; only *checked* markers are paired (1-2, 3-4, ... in time order) into
//! [`Region`]s. Labels often start with the project's [`AssetPrefix`], which lets us
//! pre-check a best guess ([`suggest_selection`]) and name new assets from the selected
//! pairs ([`infer_asset_names`]).

use crate::{
    asset::{AssetDefinition, AssetName, FORBIDDEN_FILE_CHARS},
    error::DomainError,
    marker::{pair_markers, Marker, Region},
    project::AssetPrefix,
};
use std::collections::BTreeMap;

/// Characters that separate tokens in marker labels and asset prefixes. Same set
/// [`crate::Project::output_file_name`] treats as an existing prefix separator.
pub const LABEL_SEPARATORS: &[char] = &['_', '-', '.', ' '];

fn is_sep(c: char) -> bool {
    LABEL_SEPARATORS.contains(&c)
}

/// Whether a checked marker opens or closes its pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerRole {
    In,
    Out,
}

/// Where a checked marker sits in the pairing: `pair` is the 0-based region index
/// (= the asset it maps to). An `In` with no following checked marker has no partner
/// (odd count); [`MarkerSelection::regions`] reports that as an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairSlot {
    pub pair: usize,
    pub role: MarkerRole,
}

/// All markers of one MIDI file, sorted by time (stable for equal times), each with
/// a checked flag. Indices used by every method refer to [`Self::markers`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MarkerSelection {
    markers: Vec<Marker>,
    checked: Vec<bool>,
}

impl MarkerSelection {
    /// Nothing checked.
    pub fn new(mut markers: Vec<Marker>) -> Self {
        // Stable sort keeps the file order for markers at the identical time.
        markers.sort_by(|a, b| a.position.value().total_cmp(&b.position.value()));
        let checked = vec![false; markers.len()];
        Self { markers, checked }
    }

    /// Every marker checked (the behaviour before marker selection existed).
    pub fn all_checked(markers: Vec<Marker>) -> Self {
        let mut s = Self::new(markers);
        s.check_all();
        s
    }

    pub fn markers(&self) -> &[Marker] {
        &self.markers
    }

    pub fn len(&self) -> usize {
        self.markers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.markers.is_empty()
    }

    /// `false` for an out-of-range index.
    pub fn is_checked(&self, index: usize) -> bool {
        self.checked.get(index).copied().unwrap_or(false)
    }

    /// Out-of-range indices are ignored.
    pub fn set_checked(&mut self, index: usize, checked: bool) {
        if let Some(c) = self.checked.get_mut(index) {
            *c = checked;
        }
    }

    pub fn toggle(&mut self, index: usize) {
        if let Some(c) = self.checked.get_mut(index) {
            *c = !*c;
        }
    }

    pub fn check_all(&mut self) {
        self.checked.fill(true);
    }

    pub fn clear(&mut self) {
        self.checked.fill(false);
    }

    /// Check exactly `indices` (out-of-range ones are ignored), uncheck the rest.
    pub fn check_only(&mut self, indices: impl IntoIterator<Item = usize>) {
        self.clear();
        for i in indices {
            self.set_checked(i, true);
        }
    }

    pub fn checked_count(&self) -> usize {
        self.checked.iter().filter(|c| **c).count()
    }

    /// Indices of checked markers, in time order.
    pub fn checked_indices(&self) -> Vec<usize> {
        (0..self.markers.len())
            .filter(|i| self.checked[*i])
            .collect()
    }

    /// Checked markers in time order.
    pub fn checked_markers(&self) -> Vec<Marker> {
        self.markers
            .iter()
            .zip(&self.checked)
            .filter(|(_, c)| **c)
            .map(|(m, _)| m.clone())
            .collect()
    }

    /// Per marker (same indexing as [`Self::markers`]): its pair slot if checked.
    pub fn slots(&self) -> Vec<Option<PairSlot>> {
        let mut n = 0usize;
        self.checked
            .iter()
            .map(|c| {
                c.then(|| {
                    let slot = PairSlot {
                        pair: n / 2,
                        role: if n.is_multiple_of(2) {
                            MarkerRole::In
                        } else {
                            MarkerRole::Out
                        },
                    };
                    n += 1;
                    slot
                })
            })
            .collect()
    }

    /// Regions from the checked markers only (same rules as [`pair_markers`]).
    pub fn regions(&self) -> Result<Vec<Region>, DomainError> {
        pair_markers(&self.checked_markers())
    }

    /// Replace the checked set with [`suggest_selection`]'s guess.
    pub fn apply_suggestion(
        &mut self,
        prefix: &AssetPrefix,
        assets: &[AssetDefinition],
    ) -> SuggestionBasis {
        let s = suggest_selection(&self.markers, prefix, assets);
        self.check_only(s.indices);
        s.basis
    }
}

/// Strip the project prefix from a marker label, case-insensitively.
///
/// The prefix matches with or without its trailing separator (`_ - . space`), and must
/// end at a token boundary in the label (`VO_Guide` does not match `VO_Guidex_in`).
/// Separators right after the prefix are dropped. An empty prefix returns the whole label;
/// a label that does not start with the prefix returns `None`.
pub fn strip_prefix<'a>(label: &'a str, prefix: &AssetPrefix) -> Option<&'a str> {
    let core = prefix.as_str().trim_end_matches(is_sep);
    if core.is_empty() {
        return Some(label);
    }
    let head = label.get(..core.len())?;
    if !head.eq_ignore_ascii_case(core) {
        return None;
    }
    let rest = &label[core.len()..];
    match rest.chars().next() {
        None => Some(rest),
        Some(c) if is_sep(c) => Some(rest.trim_start_matches(is_sep)),
        Some(_) => None,
    }
}

/// The label with the prefix removed when present, otherwise the whole label.
fn stripped<'a>(label: &'a str, prefix: &AssetPrefix) -> &'a str {
    strip_prefix(label, prefix).unwrap_or(label)
}

/// `punch_1_in` -> `punch_1`. Empty when the label has no separator.
fn stem(label: &str) -> &str {
    match label.rfind(is_sep) {
        Some(i) => label[..i].trim_end_matches(is_sep),
        None => "",
    }
}

/// Longest common prefix of `a` and `b` (ASCII case-insensitive), cut back to a position
/// where both labels have a separator or end, with trailing separators trimmed.
fn common_stem<'a>(a: &'a str, b: &str) -> &'a str {
    let k: usize = a
        .chars()
        .zip(b.chars())
        .take_while(|(x, y)| x.eq_ignore_ascii_case(y))
        .map(|(x, _)| x.len_utf8())
        .sum();
    let boundary = |s: &str, p: usize| s[p..].chars().next().is_none_or(is_sep);
    let cut = (0..=k)
        .rev()
        .find(|p| a.is_char_boundary(*p) && boundary(a, *p) && boundary(b, *p))
        .unwrap_or(0);
    a[..cut].trim_matches(is_sep)
}

/// Make `raw` a valid asset name: forbidden file characters become `_`.
fn sanitize(raw: &str) -> Option<AssetName> {
    let s: String = raw
        .chars()
        .map(|c| {
            if FORBIDDEN_FILE_CHARS.contains(&c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    AssetName::new(s).ok()
}

/// Asset name for one in/out pair; `number` is the 1-based pair number for the
/// `asset_<n>` fallback.
///
/// The common stem of both labels (prefix stripped) wins: `punch_1_in`/`punch_1_out`
/// and `punch_1_abc`/`punch_1_bcd` both give `punch_1`. Otherwise the in-label minus
/// its last token, then the whole in-label, then `asset_<n>`.
pub fn infer_pair_name(
    in_label: &str,
    out_label: &str,
    prefix: &AssetPrefix,
    number: usize,
) -> AssetName {
    let a = stripped(in_label, prefix).trim();
    let b = stripped(out_label, prefix).trim();
    [common_stem(a, b), stem(a), a]
        .into_iter()
        .filter(|s| !s.is_empty())
        .find_map(sanitize)
        .unwrap_or_else(|| AssetName::new(format!("asset_{number}")).expect("valid fallback"))
}

/// One asset name per checked pair, in pair order. Names are unique case-insensitively
/// (`punch`, `punch_2`, `punch_3`, ...). Fails like [`MarkerSelection::regions`] when the
/// checked markers do not form valid regions.
pub fn infer_asset_names(
    selection: &MarkerSelection,
    prefix: &AssetPrefix,
) -> Result<Vec<AssetName>, DomainError> {
    selection.regions()?;
    let checked = selection.checked_markers();
    let mut names: Vec<AssetName> = Vec::with_capacity(checked.len() / 2);
    let taken =
        |names: &[AssetName], n: &str| names.iter().any(|x| x.as_str().eq_ignore_ascii_case(n));
    for (i, [inn, out]) in checked.as_chunks::<2>().0.iter().enumerate() {
        let base = infer_pair_name(&inn.label, &out.label, prefix, i + 1);
        let name = if !taken(&names, base.as_str()) {
            base
        } else {
            (2..)
                .map(|k| format!("{}_{k}", base.as_str()))
                .find(|n| !taken(&names, n))
                .and_then(|n| AssetName::new(n).ok())
                .expect("a free suffix always exists")
        };
        names.push(name);
    }
    Ok(names)
}

/// Why [`suggest_selection`] picked the markers it did, so the UI can explain it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestionBasis {
    /// Labels matched the project's asset names (after the prefix).
    AssetNames,
    /// No assets yet: labels carrying the prefix, paired by their common stem.
    PrefixedLabels,
    /// Nothing matched and the marker count is even: everything is checked.
    AllMarkers,
    /// Nothing matched and the count is odd (or zero): nothing is checked.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// Indices into the markers passed in, ascending.
    pub indices: Vec<usize>,
    pub basis: SuggestionBasis,
}

/// Best guess of which markers to check. Pure and deterministic.
///
/// Indices refer to `markers` as given; pass time-sorted markers
/// (e.g. [`MarkerSelection::markers`]) so "first two" means "first two in time".
///
/// * With assets: a marker belongs to the asset whose name equals its stripped label or
///   prefixes it followed by a separator (longest name wins); each asset checks its first
///   two markers. Assets with fewer than two markers check none.
/// * Without assets: markers carrying the prefix are grouped by stem (stripped label minus
///   its last token); groups of exactly two are checked.
/// * Fallback: nothing matched and the total count is even -> all markers.
pub fn suggest_selection(
    markers: &[Marker],
    prefix: &AssetPrefix,
    assets: &[AssetDefinition],
) -> Suggestion {
    let (mut indices, basis) = if assets.is_empty() {
        (by_stem(markers, prefix), SuggestionBasis::PrefixedLabels)
    } else {
        (
            by_asset_name(markers, prefix, assets),
            SuggestionBasis::AssetNames,
        )
    };
    if !indices.is_empty() {
        indices.sort_unstable();
        return Suggestion { indices, basis };
    }
    if !markers.is_empty() && markers.len().is_multiple_of(2) {
        return Suggestion {
            indices: (0..markers.len()).collect(),
            basis: SuggestionBasis::AllMarkers,
        };
    }
    Suggestion {
        indices: Vec::new(),
        basis: SuggestionBasis::None,
    }
}

/// Whether `label` is `name` or starts with `name` + separator (ASCII case-insensitive).
fn names_asset(label: &str, name: &str) -> bool {
    let Some(head) = label.get(..name.len()) else {
        return false;
    };
    head.eq_ignore_ascii_case(name) && label[name.len()..].chars().next().is_none_or(is_sep)
}

fn by_asset_name(
    markers: &[Marker],
    prefix: &AssetPrefix,
    assets: &[AssetDefinition],
) -> Vec<usize> {
    let mut per_asset: Vec<Vec<usize>> = vec![Vec::new(); assets.len()];
    for (i, m) in markers.iter().enumerate() {
        let label = stripped(m.label.trim(), prefix);
        let owner = assets
            .iter()
            .enumerate()
            .filter(|(_, a)| names_asset(label, a.name.as_str()))
            // Longest name wins; ties go to the earlier asset.
            .max_by(|(ia, a), (ib, b)| {
                a.name
                    .as_str()
                    .len()
                    .cmp(&b.name.as_str().len())
                    .then(ib.cmp(ia))
            })
            .map(|(ai, _)| ai);
        if let Some(ai) = owner {
            per_asset[ai].push(i);
        }
    }
    per_asset
        .into_iter()
        .filter(|v| v.len() >= 2)
        .flat_map(|v| v.into_iter().take(2))
        .collect()
}

fn by_stem(markers: &[Marker], prefix: &AssetPrefix) -> Vec<usize> {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, m) in markers.iter().enumerate() {
        let Some(label) = strip_prefix(m.label.trim(), prefix) else {
            continue;
        };
        let s = stem(label);
        if !s.is_empty() {
            groups.entry(s.to_ascii_lowercase()).or_default().push(i);
        }
    }
    groups
        .into_values()
        .filter(|v| v.len() == 2)
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{loudness::Lufs, marker::Seconds};

    fn m(t: f64, label: &str) -> Marker {
        Marker {
            position: Seconds::new(t).unwrap(),
            label: label.into(),
        }
    }
    fn prefix(s: &str) -> AssetPrefix {
        AssetPrefix::new(s).unwrap()
    }
    fn asset(n: &str) -> AssetDefinition {
        AssetDefinition::new(AssetName::new(n).unwrap(), Lufs::new(-16.0).unwrap())
    }
    fn names(v: &[AssetName]) -> Vec<&str> {
        v.iter().map(|n| n.as_str()).collect()
    }
    const P: &str = "mus_scc_vi_skin0_";

    #[test]
    fn selection_sorts_and_toggles() {
        let mut s = MarkerSelection::new(vec![m(2.0, "b"), m(1.0, "a"), m(1.0, "a2")]);
        assert_eq!(
            s.markers()
                .iter()
                .map(|m| m.label.as_str())
                .collect::<Vec<_>>(),
            ["a", "a2", "b"]
        );
        assert_eq!(s.checked_count(), 0);
        s.toggle(2);
        s.set_checked(0, true);
        s.set_checked(99, true);
        assert!(s.is_checked(0) && !s.is_checked(1) && s.is_checked(2));
        assert!(!s.is_checked(99));
        assert_eq!(s.checked_indices(), [0, 2]);
        s.check_only([1, 7]);
        assert_eq!(s.checked_indices(), [1]);
        s.check_all();
        assert_eq!(s.checked_count(), 3);
        s.clear();
        assert_eq!(s.checked_count(), 0);
    }

    #[test]
    fn regions_come_from_checked_markers_only() {
        let mut s = MarkerSelection::new(vec![
            m(0.0, "x"),
            m(1.0, "a_in"),
            m(2.0, "y"),
            m(3.0, "a_out"),
        ]);
        assert_eq!(s.regions(), Err(DomainError::NoMarkers));
        s.check_only([1, 2, 3]);
        assert_eq!(s.regions(), Err(DomainError::OddMarkerCount(3)));
        assert!(matches!(
            infer_asset_names(&s, &prefix("")),
            Err(DomainError::OddMarkerCount(3))
        ));
        s.set_checked(2, false);
        let r = s.regions().unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].start.value(), r[0].end.value()), (1.0, 3.0));
        assert_eq!(r[0].label, "a_in");
    }

    #[test]
    fn slots_badge_checked_rows() {
        let mut s = MarkerSelection::new((0..5).map(|i| m(i as f64, "m")).collect());
        s.check_only([0, 2, 3, 4]);
        let slot = |pair, role| Some(PairSlot { pair, role });
        assert_eq!(
            s.slots(),
            vec![
                slot(0, MarkerRole::In),
                None,
                slot(0, MarkerRole::Out),
                slot(1, MarkerRole::In),
                slot(1, MarkerRole::Out),
            ]
        );
    }

    #[test]
    fn strip_prefix_variants() {
        let label = "mus_scc_vi_skin0_punch_1_in";
        for p in [
            P,
            "mus_scc_vi_skin0",
            "MUS_SCC_VI_SKIN0_",
            "mus_scc_vi_skin0-",
        ] {
            assert_eq!(strip_prefix(label, &prefix(p)), Some("punch_1_in"), "{p}");
        }
        assert_eq!(strip_prefix("MUS_SCC_vi_skin0_x", &prefix(P)), Some("x"));
        assert_eq!(strip_prefix("punch_1_in", &prefix(P)), None);
        assert_eq!(strip_prefix("mus_scc_vi_skin01_x", &prefix(P)), None);
        assert_eq!(strip_prefix("punch_1_in", &prefix("")), Some("punch_1_in"));
        assert_eq!(strip_prefix("VO", &prefix("vo")), Some(""));
    }

    #[test]
    fn infers_names_for_both_user_examples() {
        let p = prefix(P);
        let n = |a, b| infer_pair_name(a, b, &p, 1);
        assert_eq!(
            n(
                "mus_scc_vi_skin0_punch_1_in",
                "mus_scc_vi_skin0_punch_1_out"
            )
            .as_str(),
            "punch_1"
        );
        assert_eq!(
            n(
                "mus_scc_vi_skin0_punch_1_abc",
                "mus_scc_vi_skin0_punch_1_bcd"
            )
            .as_str(),
            "punch_1"
        );
        // Prefix given without trailing separator, different case.
        let p2 = prefix("MUS_SCC_VI_SKIN0");
        assert_eq!(
            infer_pair_name(
                "mus_scc_vi_skin0_kick-in",
                "mus_scc_vi_skin0_kick-out",
                &p2,
                1
            )
            .as_str(),
            "kick"
        );
    }

    #[test]
    fn name_fallbacks() {
        let p = prefix(P);
        // Labels without prefix still work.
        assert_eq!(
            infer_pair_name("punch_1_in", "punch_1_out", &p, 1).as_str(),
            "punch_1"
        );
        // Token boundary: `punch_10` vs `punch_1` share only `punch`.
        assert_eq!(
            infer_pair_name("punch_10_in", "punch_1_out", &p, 1).as_str(),
            "punch"
        );
        // Nothing in common: in-label minus last token.
        assert_eq!(infer_pair_name("hit_a_in", "end", &p, 1).as_str(), "hit_a");
        // Single token: whole in-label.
        assert_eq!(infer_pair_name("start", "end", &p, 1).as_str(), "start");
        // Empty after prefix: numbered.
        assert_eq!(infer_pair_name(P, "", &p, 3).as_str(), "asset_3");
        // Forbidden file characters are replaced.
        assert_eq!(
            infer_pair_name("a:b/c_in", "a:b/c_out", &p, 1).as_str(),
            "a_b_c"
        );
    }

    #[test]
    fn inferred_names_are_deduplicated() {
        let s = MarkerSelection::all_checked(vec![
            m(0.0, "hit_in"),
            m(1.0, "hit_out"),
            m(2.0, "HIT_in"),
            m(3.0, "HIT_out"),
            m(4.0, "hit_in"),
            m(5.0, "hit_out"),
        ]);
        let v = infer_asset_names(&s, &prefix("")).unwrap();
        assert_eq!(names(&v), ["hit", "HIT_2", "hit_3"]);
    }

    #[test]
    fn suggests_from_asset_names() {
        let markers = vec![
            m(0.0, "mus_scc_vi_skin0_intro_in"),
            m(1.0, "mus_scc_vi_skin0_punch_1_in"),
            m(2.0, "mus_scc_vi_skin0_punch_1_out"),
            m(3.0, "mus_scc_vi_skin0_punch_1_extra"),
            m(4.0, "random"),
            m(5.0, "PUNCH_10_a"),
            m(6.0, "punch_10_b"),
        ];
        let assets = [asset("punch_1"), asset("punch_10"), asset("missing")];
        let s = suggest_selection(&markers, &prefix(P), &assets);
        assert_eq!(s.basis, SuggestionBasis::AssetNames);
        assert_eq!(s.indices, [1, 2, 5, 6]);

        // Longest asset name wins over a shorter one that also prefixes the label.
        let assets = [asset("punch"), asset("punch_1")];
        let s = suggest_selection(&markers[1..3], &prefix(P), &assets);
        assert_eq!(s.indices, [0, 1]);
    }

    #[test]
    fn suggests_from_prefix_without_assets() {
        let mut sel = MarkerSelection::new(vec![
            m(0.0, "click"),
            m(1.0, "mus_scc_vi_skin0_punch_1_in"),
            m(2.0, "mus_scc_vi_skin0_punch_1_out"),
            m(3.0, "mus_scc_vi_skin0_lonely_in"),
            m(4.0, "other_kick_in"),
            m(5.0, "other_kick_out"),
            m(6.0, "MUS_SCC_VI_SKIN0_Kick_abc"),
            m(7.0, "mus_scc_vi_skin0_kick_bcd"),
        ]);
        let p = prefix("mus_scc_vi_skin0");
        assert_eq!(
            sel.apply_suggestion(&p, &[]),
            SuggestionBasis::PrefixedLabels
        );
        assert_eq!(sel.checked_indices(), [1, 2, 6, 7]);
        let v = infer_asset_names(&sel, &p).unwrap();
        assert_eq!(names(&v), ["punch_1", "Kick"]);
    }

    #[test]
    fn falls_back_to_all_when_even_and_nothing_matches() {
        let markers: Vec<Marker> = (0..4).map(|i| m(i as f64, "marker")).collect();
        let s = suggest_selection(&markers, &prefix(P), &[]);
        assert_eq!(s.basis, SuggestionBasis::AllMarkers);
        assert_eq!(s.indices, [0, 1, 2, 3]);
        let s = suggest_selection(&markers, &prefix(P), &[asset("nope")]);
        assert_eq!(s.basis, SuggestionBasis::AllMarkers);
        let s = suggest_selection(&markers[..3], &prefix(P), &[]);
        assert_eq!(s.basis, SuggestionBasis::None);
        assert!(s.indices.is_empty());
        assert_eq!(
            suggest_selection(&[], &prefix(P), &[]).basis,
            SuggestionBasis::None
        );
    }
}
