//! Default names for newly created things.

/// `base`, then `base 2`, `base 3`, ... — the first one not already in `existing`
/// (compared case-insensitively, after trimming, so "new project " still collides).
pub fn unique_name<'a>(base: &str, existing: impl IntoIterator<Item = &'a str>) -> String {
    let taken: std::collections::HashSet<String> = existing
        .into_iter()
        .map(|n| n.trim().to_lowercase())
        .collect();
    if !taken.contains(&base.to_lowercase()) {
        return base.to_string();
    }
    (2..)
        .map(|i| format!("{base} {i}"))
        .find(|n| !taken.contains(&n.to_lowercase()))
        .expect("an unbounded range always yields a free name")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_free_suffix() {
        assert_eq!(unique_name("New project", []), "New project");
        assert_eq!(unique_name("New project", ["Other"]), "New project");
        assert_eq!(unique_name("New project", ["New project"]), "New project 2");
        assert_eq!(
            unique_name(
                "New project",
                ["new project", "New project 2", "New project 4"]
            ),
            "New project 3"
        );
        assert_eq!(
            unique_name("New project", [" New Project "]),
            "New project 2"
        );
    }
}
