//! Marker picker + MIDI preview: which markers the user checked, why they were
//! pre-checked, whether the checked set forms valid regions, and the region → asset
//! table for exactly those regions (so the preview is what processing slices).
//!
//! The selection is session state: it lives as long as the loaded MIDI and is never
//! saved. It is re-suggested only when a MIDI is (re)loaded or on "Use suggestion";
//! prefix / asset edits keep the user's manual checks.
use domain::{
    infer_asset_names, strip_prefix, suggest_selection, AssetDefinition, AssetPrefix, DomainError,
    Marker, MarkerRole, MarkerSelection, Region, SuggestionBasis,
};

use super::format;

/// Result of reading a MIDI file's markers.
#[derive(Debug, Clone, PartialEq)]
pub enum MarkerPreview {
    /// Reading the MIDI failed (I/O, parse).
    Error(String),
    Loaded(MarkerPicker),
}

impl MarkerPreview {
    /// Wrap a read result; on success the best guess is pre-checked.
    pub fn from_markers(
        markers: Result<Vec<Marker>, String>,
        prefix: &AssetPrefix,
        assets: &[AssetDefinition],
    ) -> Self {
        match markers {
            Err(e) => Self::Error(e),
            Ok(m) => Self::Loaded(MarkerPicker::suggested(m, prefix, assets)),
        }
    }

    pub fn picker(&self) -> Option<&MarkerPicker> {
        match self {
            Self::Loaded(p) => Some(p),
            Self::Error(_) => None,
        }
    }

    pub fn picker_mut(&mut self) -> Option<&mut MarkerPicker> {
        match self {
            Self::Loaded(p) => Some(p),
            Self::Error(_) => None,
        }
    }
}

/// The user's marker selection plus how the current pre-check came about.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerPicker {
    pub selection: MarkerSelection,
    /// Why the last suggestion checked what it did.
    pub basis: SuggestionBasis,
    /// The prefix the last suggestion used (for the explanation line).
    basis_prefix: String,
    /// Checks changed by hand since the last suggestion.
    pub edited: bool,
}

impl MarkerPicker {
    pub fn suggested(
        markers: Vec<Marker>,
        prefix: &AssetPrefix,
        assets: &[AssetDefinition],
    ) -> Self {
        let mut p = Self {
            selection: MarkerSelection::new(markers),
            basis: SuggestionBasis::None,
            basis_prefix: String::new(),
            edited: false,
        };
        p.use_suggestion(prefix, assets);
        p
    }

    /// Re-apply the best guess for the current prefix and assets.
    pub fn use_suggestion(&mut self, prefix: &AssetPrefix, assets: &[AssetDefinition]) {
        self.basis = self.selection.apply_suggestion(prefix, assets);
        self.basis_prefix = prefix.as_str().to_string();
        self.edited = false;
    }

    /// Whether "Use suggestion" would change the checks.
    pub fn suggestion_differs(&self, prefix: &AssetPrefix, assets: &[AssetDefinition]) -> bool {
        let s = suggest_selection(self.selection.markers(), prefix, assets);
        s.indices != self.selection.checked_indices()
    }

    pub fn toggle(&mut self, index: usize) {
        self.selection.toggle(index);
        self.edited = true;
    }

    pub fn select_all(&mut self) {
        self.selection.check_all();
        self.edited = true;
    }

    pub fn clear(&mut self) {
        self.selection.clear();
        self.edited = true;
    }

    /// "3 of 8 markers checked"
    pub fn count_text(&self) -> String {
        let total = self.selection.len();
        format!(
            "{} of {total} marker{} checked",
            self.selection.checked_count(),
            plural(total)
        )
    }

    pub fn validity(&self) -> Validity {
        match self.selection.regions() {
            Ok(r) => Validity::Valid(r.len()),
            Err(DomainError::NoMarkers) => Validity::Nothing,
            Err(DomainError::OddMarkerCount(_)) => Validity::Odd,
            Err(DomainError::EmptyOrInvertedRegion { index, .. }) => {
                Validity::Inverted { pair: index }
            }
            Err(DomainError::OverlappingRegions { index }) => Validity::Overlap { pair: index },
            Err(e) => Validity::Other(e.to_string()),
        }
    }

    /// One line explaining the last pre-check.
    pub fn basis_text(&self) -> String {
        let why = match self.basis {
            SuggestionBasis::AssetNames => {
                "Pre-checked the markers whose labels match this project's asset names.".to_string()
            }
            SuggestionBasis::PrefixedLabels if self.basis_prefix.is_empty() => {
                "Pre-checked markers that pair up by label (like punch_1_in / punch_1_out).".into()
            }
            SuggestionBasis::PrefixedLabels => format!(
                "Pre-checked markers starting with the asset prefix \u{201c}{}\u{201d} that pair up by label.",
                self.basis_prefix
            ),
            SuggestionBasis::AllMarkers => {
                "No labels matched this project, so every marker is checked.".into()
            }
            SuggestionBasis::None => {
                "No labels matched this project. Check the markers to slice by hand.".into()
            }
        };
        if self.edited {
            format!("Edited by hand. {why}")
        } else {
            why
        }
    }

    /// One row per marker, in time order.
    pub fn rows(&self, prefix: &AssetPrefix) -> Vec<MarkerRow> {
        let problem_pair = match self.validity() {
            Validity::Inverted { pair } | Validity::Overlap { pair } => Some(pair),
            _ => None,
        };
        let odd = self.selection.checked_count() % 2 == 1;
        let slots = self.selection.slots();
        let last_checked = slots.iter().rposition(Option::is_some);
        self.selection
            .markers()
            .iter()
            .zip(slots)
            .enumerate()
            .map(|(index, (m, slot))| {
                let (prefix_part, rest) = split_label(&m.label, prefix);
                let badge = slot.map(|s| {
                    let orphan = odd && last_checked == Some(index);
                    PairBadge {
                        text: match (s.role, orphan) {
                            (MarkerRole::In, true) => format!("In {} · no Out", s.pair + 1),
                            (MarkerRole::In, false) => format!("In {}", s.pair + 1),
                            (MarkerRole::Out, _) => format!("Out {}", s.pair + 1),
                        },
                        role: s.role,
                        problem: orphan || problem_pair == Some(s.pair),
                    }
                });
                MarkerRow {
                    index,
                    time: format::seconds(m.position.value()),
                    prefix_part,
                    rest,
                    checked: self.selection.is_checked(index),
                    badge,
                }
            })
            .collect()
    }

    /// Region → asset table for the checked markers; `None` while they are not valid.
    pub fn table(&self, assets: &[AssetDefinition]) -> Option<PreviewTable> {
        self.selection
            .regions()
            .ok()
            .map(|r| build_table(&r, assets))
    }

    /// Offer to create asset definitions from the checked pairs.
    ///
    /// Prominent when the project has no assets yet; a quiet secondary offer when it
    /// has assets but none of their names match a marker label. `None` otherwise, or
    /// while the checked markers do not form valid regions.
    pub fn create_offer(
        &self,
        prefix: &AssetPrefix,
        assets: &[AssetDefinition],
    ) -> Option<CreateOffer> {
        let prominent = assets.is_empty();
        let unmatched = !prominent
            && suggest_selection(self.selection.markers(), prefix, assets).basis
                != SuggestionBasis::AssetNames;
        if !prominent && !unmatched {
            return None;
        }
        let names = infer_asset_names(&self.selection, prefix).ok()?;
        (!names.is_empty()).then(|| CreateOffer {
            names: names.iter().map(|n| n.as_str().to_string()).collect(),
            prominent,
        })
    }

    /// Why processing cannot start with this selection; `None` when it can.
    pub fn process_blocker(&self, asset_count: usize) -> Option<String> {
        match self.validity() {
            Validity::Valid(n) if n == asset_count => None,
            Validity::Valid(n) => Some(count_mismatch(n, asset_count)),
            Validity::Nothing => Some("Check the In and Out markers to slice.".into()),
            _ => Some("Fix the checked markers first (see above the list).".into()),
        }
    }
}

/// Whether the checked markers form regions, in the user's terms.
#[derive(Debug, Clone, PartialEq)]
pub enum Validity {
    Nothing,
    /// Number of regions.
    Valid(usize),
    Odd,
    /// 0-based pair index.
    Inverted {
        pair: usize,
    },
    Overlap {
        pair: usize,
    },
    Other(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Ok,
    Problem,
}

impl Validity {
    pub fn text(&self) -> String {
        match self {
            Self::Nothing => "Check an In and an Out marker for each asset.".into(),
            Self::Valid(n) => format!("{n} region{}", plural(*n)),
            Self::Odd => {
                "Odd number checked: the last In has no Out. Check one more marker or uncheck one."
                    .into()
            }
            Self::Inverted { pair } => format!(
                "Pair {}: In and Out are at the same time. Pick a later Out marker.",
                pair + 1
            ),
            Self::Overlap { pair } => {
                format!(
                    "Pair {} starts before pair {} ends. Uncheck markers so the pairs don't overlap.",
                    pair + 1,
                    pair
                )
            }
            Self::Other(e) => e.clone(),
        }
    }

    pub fn tone(&self) -> Tone {
        match self {
            Self::Nothing => Tone::Neutral,
            Self::Valid(_) => Tone::Ok,
            _ => Tone::Problem,
        }
    }
}

/// One marker in the picker.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerRow {
    pub index: usize,
    pub time: String,
    /// The part of the label matching the asset prefix (shown de-emphasised).
    pub prefix_part: Option<String>,
    pub rest: String,
    pub checked: bool,
    /// Set for checked markers.
    pub badge: Option<PairBadge>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PairBadge {
    /// `In 2`, `Out 2`, `In 3 · no Out`
    pub text: String,
    pub role: MarkerRole,
    /// The pair is what makes the selection invalid.
    pub problem: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreateOffer {
    pub names: Vec<String>,
    pub prominent: bool,
}

impl CreateOffer {
    /// "Create 3 assets from checked markers" / "Add …" when assets already exist.
    pub fn action_label(&self) -> String {
        let n = self.names.len();
        let verb = if self.prominent { "Create" } else { "Add" };
        format!("{verb} {n} asset{} from checked markers", plural(n))
    }
}

/// `label` split into the matched prefix (with its separator) and the rest.
fn split_label(label: &str, prefix: &AssetPrefix) -> (Option<String>, String) {
    if prefix.as_str().is_empty() {
        return (None, label.to_string());
    }
    match strip_prefix(label, prefix) {
        Some(rest) if !rest.is_empty() => {
            let head = &label[..label.len() - rest.len()];
            (Some(head.to_string()), rest.to_string())
        }
        _ => (None, label.to_string()),
    }
}

/// "The checked markers form 3 regions but the project has 2 assets."
fn count_mismatch(regions: usize, assets: usize) -> String {
    format!(
        "The checked markers form {regions} region{} but the project has {assets} asset{}. Check one In/Out pair per asset, or add or remove assets.",
        plural(regions),
        plural(assets)
    )
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewRow {
    pub index: usize,
    pub region: Option<Region>,
    pub asset_name: Option<String>,
}

impl PreviewRow {
    /// A row is a problem when a region has no asset or an asset has no region.
    pub fn is_unmatched(&self) -> bool {
        self.region.is_none() || self.asset_name.is_none()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewTable {
    pub rows: Vec<PreviewRow>,
    /// Set when region and asset counts differ (the domain's own error message).
    pub mismatch: Option<String>,
}

/// Region n maps to asset n (the same rule `plan_slices` applies). Rows extend to
/// the longer of the two lists so the user can see what is missing.
pub fn build_table(regions: &[Region], assets: &[AssetDefinition]) -> PreviewTable {
    let len = regions.len().max(assets.len());
    let rows = (0..len)
        .map(|i| PreviewRow {
            index: i,
            region: regions.get(i).cloned(),
            asset_name: assets.get(i).map(|a| a.name.as_str().to_string()),
        })
        .collect();
    let mismatch = (regions.len() != assets.len()).then(|| {
        format!(
            "{} Check or uncheck markers, or change the asset list.",
            count_mismatch(regions.len(), assets.len())
        )
    });
    PreviewTable { rows, mismatch }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{AssetName, Lufs, Seconds};

    const PREFIX: &str = "mus_scc_vi_skin0_";

    fn mk(t: f64, label: &str) -> Marker {
        Marker {
            position: Seconds::new(t).unwrap(),
            label: label.into(),
        }
    }
    fn asset(n: &str) -> AssetDefinition {
        AssetDefinition::new(AssetName::new(n).unwrap(), Lufs::new(-16.0).unwrap())
    }
    fn prefix(p: &str) -> AssetPrefix {
        AssetPrefix::new(p).unwrap()
    }
    /// Two prefixed pairs, plus an unrelated count-in marker and a stray one.
    fn markers() -> Vec<Marker> {
        vec![
            mk(0.0, "count_in"),
            mk(1.0, "mus_scc_vi_skin0_punch_1_in"),
            mk(2.0, "mus_scc_vi_skin0_punch_1_out"),
            mk(3.0, "mus_scc_vi_skin0_kick_abc"),
            mk(4.0, "mus_scc_vi_skin0_kick_bcd"),
            mk(5.0, "end"),
        ]
    }
    fn loaded(assets: &[AssetDefinition]) -> MarkerPicker {
        MarkerPicker::suggested(markers(), &prefix(PREFIX), assets)
    }

    #[test]
    fn read_error_is_kept() {
        let p = MarkerPreview::from_markers(Err("boom".into()), &prefix(""), &[]);
        assert_eq!(p, MarkerPreview::Error("boom".into()));
        assert!(p.picker().is_none());
    }

    #[test]
    fn prechecks_prefixed_pairs_without_assets() {
        let p = loaded(&[]);
        assert_eq!(p.selection.checked_indices(), vec![1, 2, 3, 4]);
        assert_eq!(p.basis, SuggestionBasis::PrefixedLabels);
        assert!(p.basis_text().contains(PREFIX));
        assert_eq!(p.count_text(), "4 of 6 markers checked");
        assert_eq!(p.validity(), Validity::Valid(2));
        assert_eq!(p.validity().tone(), Tone::Ok);
        assert!(!p.edited);
    }

    #[test]
    fn prechecks_by_asset_names() {
        let p = loaded(&[asset("kick")]);
        assert_eq!(p.selection.checked_indices(), vec![3, 4]);
        assert!(p.basis_text().contains("asset names"));
        assert_eq!(p.process_blocker(1), None);
    }

    #[test]
    fn manual_edits_are_marked_and_suggestion_restores() {
        let mut p = loaded(&[]);
        p.toggle(0);
        assert!(p.edited);
        assert!(p.basis_text().starts_with("Edited by hand."));
        assert_eq!(p.validity(), Validity::Odd);
        assert_eq!(p.validity().tone(), Tone::Problem);
        assert!(p.suggestion_differs(&prefix(PREFIX), &[]));
        p.use_suggestion(&prefix(PREFIX), &[]);
        assert!(!p.edited);
        assert!(!p.suggestion_differs(&prefix(PREFIX), &[]));
        assert_eq!(p.selection.checked_count(), 4);
    }

    #[test]
    fn select_all_and_clear() {
        let mut p = loaded(&[]);
        p.select_all();
        assert_eq!(p.validity(), Validity::Valid(3));
        p.clear();
        assert_eq!(p.validity(), Validity::Nothing);
        assert_eq!(p.validity().tone(), Tone::Neutral);
        assert_eq!(p.count_text(), "0 of 6 markers checked");
        assert!(p.table(&[]).is_none());
        assert!(p.process_blocker(0).unwrap().contains("Check"));
    }

    #[test]
    fn rows_split_prefix_and_badge_pairs() {
        let p = loaded(&[]);
        let rows = p.rows(&prefix(PREFIX));
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].prefix_part, None);
        assert_eq!(rows[0].rest, "count_in");
        assert!(rows[0].badge.is_none());
        assert_eq!(rows[1].prefix_part.as_deref(), Some(PREFIX));
        assert_eq!(rows[1].rest, "punch_1_in");
        assert_eq!(rows[1].time, "1.000 s");
        assert_eq!(rows[1].badge.as_ref().unwrap().text, "In 1");
        assert_eq!(rows[2].badge.as_ref().unwrap().text, "Out 1");
        assert_eq!(rows[4].badge.as_ref().unwrap().text, "Out 2");
        assert!(rows
            .iter()
            .filter_map(|r| r.badge.as_ref())
            .all(|b| !b.problem));
    }

    #[test]
    fn odd_selection_flags_the_orphan_in() {
        let mut p = loaded(&[]);
        p.toggle(5);
        let rows = p.rows(&prefix(PREFIX));
        let b = rows[5].badge.as_ref().unwrap();
        assert_eq!(b.text, "In 3 · no Out");
        assert!(b.problem);
        assert!(!rows[1].badge.as_ref().unwrap().problem);
        assert!(p.process_blocker(2).unwrap().contains("Fix"));
    }

    #[test]
    fn zero_length_pair_is_reported_on_both_rows() {
        let mut p = MarkerPicker::suggested(
            vec![mk(1.0, "a"), mk(1.0, "b")],
            &prefix(""),
            &[asset("zzz")],
        );
        p.select_all();
        assert_eq!(p.validity(), Validity::Inverted { pair: 0 });
        assert!(p.validity().text().starts_with("Pair 1:"));
        let rows = p.rows(&prefix(""));
        assert!(rows.iter().all(|r| r.badge.as_ref().unwrap().problem));
    }

    #[test]
    fn empty_prefix_shows_whole_label() {
        assert_eq!(split_label("abc_in", &prefix("")), (None, "abc_in".into()));
        assert_eq!(split_label("x_in", &prefix("mus")), (None, "x_in".into()));
        assert_eq!(
            split_label("MUS-a_in", &prefix("mus")),
            (Some("MUS-".into()), "a_in".into())
        );
    }

    #[test]
    fn create_offer_without_assets_lists_inferred_names() {
        let p = loaded(&[]);
        let offer = p.create_offer(&prefix(PREFIX), &[]).unwrap();
        assert!(offer.prominent);
        assert_eq!(offer.names, vec!["punch_1", "kick"]);
        assert_eq!(offer.action_label(), "Create 2 assets from checked markers");
    }

    #[test]
    fn create_offer_is_secondary_when_no_asset_matches() {
        let p = loaded(&[asset("nope")]);
        let offer = p.create_offer(&prefix(PREFIX), &[asset("nope")]).unwrap();
        assert!(!offer.prominent);
        assert!(offer.action_label().starts_with("Add"));
        // A matching asset hides the offer.
        assert!(p.create_offer(&prefix(PREFIX), &[asset("kick")]).is_none());
    }

    #[test]
    fn create_offer_needs_valid_pairs() {
        let mut p = loaded(&[]);
        p.toggle(0);
        assert!(p.create_offer(&prefix(PREFIX), &[]).is_none());
        p.clear();
        assert!(p.create_offer(&prefix(PREFIX), &[]).is_none());
    }

    #[test]
    fn table_and_blocker_follow_selection_not_all_markers() {
        let p = loaded(&[asset("punch_1"), asset("kick")]);
        let t = p.table(&[asset("punch_1"), asset("kick")]).unwrap();
        assert!(t.mismatch.is_none());
        assert_eq!(t.rows[0].region.as_ref().unwrap().start.value(), 1.0);
        assert_eq!(p.process_blocker(2), None);
        let msg = p.process_blocker(3).unwrap();
        assert!(
            msg.contains("2 regions") && msg.contains("3 assets"),
            "{msg}"
        );
    }

    #[test]
    fn manual_checks_survive_prefix_and_asset_changes() {
        // The picker holds the checks; nothing re-suggests unless asked to.
        let mut p = loaded(&[]);
        p.toggle(1);
        p.toggle(2);
        let before = p.selection.checked_indices();
        let _ = p.rows(&prefix("other"));
        let _ = p.create_offer(&prefix("other"), &[asset("kick")]);
        assert_eq!(p.selection.checked_indices(), before);
    }

    #[test]
    fn table_maps_by_order_and_flags_mismatch() {
        let regions = MarkerSelection::all_checked(vec![
            mk(0.0, "a"),
            mk(1.0, "b"),
            mk(2.0, "c"),
            mk(3.0, "d"),
        ])
        .regions()
        .unwrap();
        let t = build_table(&regions, &[asset("a"), asset("b")]);
        assert!(t.mismatch.is_none());
        assert_eq!(t.rows[1].asset_name.as_deref(), Some("b"));
        assert_eq!(t.rows[1].region.as_ref().unwrap().start.value(), 2.0);

        let t = build_table(&regions, &[asset("a"), asset("b"), asset("c")]);
        assert_eq!(t.rows.len(), 3);
        assert!(t.rows[2].is_unmatched());
        assert!(t.mismatch.unwrap().contains("2 regions"));
    }
}
