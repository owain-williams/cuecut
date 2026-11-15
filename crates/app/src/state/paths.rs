//! How file system paths are shown and which picked files are accepted.
use std::path::Path;

/// A path split for display: the file/folder name shown prominently, its parent
/// folder shown muted and shortened from the start (the end is the useful part).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathDisplay {
    pub name: String,
    pub parent: String,
    /// The untouched path, for a hover tooltip.
    pub full: String,
}

/// Longest parent string (in characters) shown before it is shortened.
pub const MAX_PARENT_CHARS: usize = 60;

impl PathDisplay {
    pub fn new(path: &Path) -> Self {
        let full = path.display().to_string();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| full.clone());
        let parent = path
            .parent()
            .filter(|_| path.file_name().is_some())
            .map(|p| truncate_start(&p.display().to_string(), MAX_PARENT_CHARS))
            .unwrap_or_default();
        Self { name, parent, full }
    }
}

/// Keep the last `max_chars` characters, prefixing "…" when anything was cut.
pub fn truncate_start(s: &str, max_chars: usize) -> String {
    let len = s.chars().count();
    if len <= max_chars {
        return s.to_string();
    }
    let keep = max_chars.saturating_sub(1);
    let tail: String = s.chars().skip(len - keep).collect();
    format!("…{tail}")
}

/// True when `path` has one of `extensions` (case-insensitive, without the dot).
pub fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| extensions.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

pub const MIDI_EXTENSIONS: [&str; 2] = ["mid", "midi"];
pub const WAV_EXTENSIONS: [&str; 2] = ["wav", "wave"];

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn splits_name_and_parent() {
        let p = PathBuf::from("/Users/me/Audio/take.wav");
        let d = PathDisplay::new(&p);
        assert_eq!(d.name, "take.wav");
        assert_eq!(d.parent, "/Users/me/Audio");
        assert_eq!(d.full, "/Users/me/Audio/take.wav");
    }

    #[test]
    fn root_has_no_parent() {
        let d = PathDisplay::new(Path::new("/"));
        assert_eq!(d.name, "/");
        assert_eq!(d.parent, "");
    }

    #[test]
    fn long_parent_is_cut_from_the_start() {
        let deep = format!("/{}/out/x.wav", "a".repeat(100));
        let d = PathDisplay::new(Path::new(&deep));
        assert_eq!(d.parent.chars().count(), MAX_PARENT_CHARS);
        assert!(d.parent.starts_with('…'));
        assert!(d.parent.ends_with("aaa/out"));
    }

    #[test]
    fn truncates_by_chars_not_bytes() {
        assert_eq!(truncate_start("abc", 3), "abc");
        assert_eq!(truncate_start("abcdef", 4), "…def");
        assert_eq!(truncate_start("ééééé", 3), "…éé");
    }

    #[test]
    fn extension_filter() {
        assert!(has_extension(Path::new("a/b.MID"), &MIDI_EXTENSIONS));
        assert!(has_extension(Path::new("b.midi"), &MIDI_EXTENSIONS));
        assert!(!has_extension(Path::new("b.wav"), &MIDI_EXTENSIONS));
        assert!(has_extension(Path::new("b.Wave"), &WAV_EXTENSIONS));
        assert!(!has_extension(Path::new("wav"), &WAV_EXTENSIONS));
    }
}
