use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use super::AppEntry;

pub const MAX_RESULTS: usize = 50;

/// Fuzzy-ranks `entries` (expected sorted by name) against `query`.
/// Order: match score desc, then shorter name, then name A–Z. An empty query keeps the
/// alphabetical order. At most [`MAX_RESULTS`] entries.
pub fn rank<'a>(entries: &'a [AppEntry], query: &str) -> Vec<&'a AppEntry> {
    let query = query.trim();
    if query.is_empty() {
        return entries.iter().take(MAX_RESULTS).collect();
    }

    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, &AppEntry)> = entries
        .iter()
        .filter_map(|entry| {
            let score = pattern.score(Utf32Str::new(&entry.name, &mut buf), &mut matcher)?;
            Some((score, entry))
        })
        .collect();

    scored.sort_by(|(sa, a), (sb, b)| {
        sb.cmp(sa)
            .then_with(|| a.name.chars().count().cmp(&b.name.chars().count()))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    scored
        .into_iter()
        .take(MAX_RESULTS)
        .map(|(_, e)| e)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(names: &[&str]) -> Vec<AppEntry> {
        let mut v: Vec<AppEntry> = names
            .iter()
            .map(|n| AppEntry {
                name: (*n).to_owned(),
                path: format!("/Applications/{n}.app"),
            })
            .collect();
        v.sort_by_key(|a| a.name.to_lowercase());
        v
    }

    fn names<'a>(ranked: &[&'a AppEntry]) -> Vec<&'a str> {
        ranked.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn subsequence_matches() {
        let apps = entries(&["Visual Studio Code", "Safari", "Notes"]);
        assert_eq!(names(&rank(&apps, "vsc")), ["Visual Studio Code"]);
    }

    #[test]
    fn prefix_ranks_above_scattered() {
        let apps = entries(&["Alternative Remote", "Terminal"]);
        assert_eq!(
            names(&rank(&apps, "term")),
            ["Terminal", "Alternative Remote"]
        );
    }

    #[test]
    fn case_insensitive() {
        let apps = entries(&["Safari"]);
        assert_eq!(names(&rank(&apps, "SAF")), ["Safari"]);
    }

    #[test]
    fn no_match_is_empty() {
        let apps = entries(&["Safari", "Notes"]);
        assert!(rank(&apps, "zzz").is_empty());
    }

    #[test]
    fn ties_prefer_shorter_name() {
        let apps = entries(&["Notes Pro", "Notes"]);
        assert_eq!(names(&rank(&apps, "notes")), ["Notes", "Notes Pro"]);
    }

    #[test]
    fn empty_query_is_alphabetical() {
        let apps = entries(&["safari", "Calculator", "Notes"]);
        assert_eq!(names(&rank(&apps, "  ")), ["Calculator", "Notes", "safari"]);
    }

    #[test]
    fn capped_at_max_results() {
        let owned: Vec<String> = (0..120).map(|i| format!("App {i:03}")).collect();
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        let apps = entries(&refs);
        assert_eq!(rank(&apps, "app").len(), MAX_RESULTS);
        assert_eq!(rank(&apps, "").len(), MAX_RESULTS);
    }
}
