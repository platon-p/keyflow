use std::cmp::Ordering;

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use super::AppEntry;

pub const MAX_RESULTS: usize = 50;

/// Maximum extra weight usage can add to a match score (final score ≤ score × (1 + this)).
/// Kept low enough that a scattered match never overtakes a prefix/word-start match.
const MAX_BOOST: f64 = 0.5;
/// Frecency at which the boost reaches half of [`MAX_BOOST`].
const BOOST_HALF_FRECENCY: f64 = 10.0;

fn boost(frecency: f64) -> f64 {
    if frecency <= 0.0 {
        return 1.0;
    }
    1.0 + MAX_BOOST * frecency / (frecency + BOOST_HALF_FRECENCY)
}

fn by_name(a: &AppEntry, b: &AppEntry) -> Ordering {
    a.name.to_lowercase().cmp(&b.name.to_lowercase())
}

/// Fuzzy-ranks `entries` (expected sorted by name) against `query`, using `frecency(path)`
/// (0 when there is no history) to favor frequently and recently used apps.
///
/// Query: match score × bounded usage boost desc, then shorter name, then name A–Z.
/// Empty query: apps with usage by frecency desc (ties A–Z), then the rest A–Z.
/// At most [`MAX_RESULTS`] entries.
pub fn rank<'a>(
    entries: &'a [AppEntry],
    query: &str,
    frecency: impl Fn(&str) -> f64,
) -> Vec<&'a AppEntry> {
    let query = query.trim();
    if query.is_empty() {
        let mut used: Vec<(f64, &AppEntry)> = Vec::new();
        let mut rest: Vec<&AppEntry> = Vec::new();
        for entry in entries {
            let f = frecency(&entry.path);
            if f > 0.0 {
                used.push((f, entry));
            } else {
                rest.push(entry);
            }
        }
        used.sort_by(|(fa, a), (fb, b)| fb.total_cmp(fa).then_with(|| by_name(a, b)));
        return used
            .into_iter()
            .map(|(_, e)| e)
            .chain(rest)
            .take(MAX_RESULTS)
            .collect();
    }

    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::new();
    let mut scored: Vec<(f64, &AppEntry)> = entries
        .iter()
        .filter_map(|entry| {
            let score = pattern.score(Utf32Str::new(&entry.name, &mut buf), &mut matcher)?;
            Some((f64::from(score) * boost(frecency(&entry.path)), entry))
        })
        .collect();

    scored.sort_by(|(sa, a), (sb, b)| {
        sb.total_cmp(sa)
            .then_with(|| a.name.chars().count().cmp(&b.name.chars().count()))
            .then_with(|| by_name(a, b))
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

    fn rank_plain<'a>(apps: &'a [AppEntry], query: &str) -> Vec<&'a AppEntry> {
        rank(apps, query, |_| 0.0)
    }

    fn with_usage<'a>(
        apps: &'a [AppEntry],
        query: &str,
        usage: &[(&str, f64)],
    ) -> Vec<&'a AppEntry> {
        rank(apps, query, |path| {
            usage
                .iter()
                .find(|(n, _)| format!("/Applications/{n}.app") == path)
                .map_or(0.0, |(_, f)| *f)
        })
    }

    fn names<'a>(ranked: &[&'a AppEntry]) -> Vec<&'a str> {
        ranked.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn subsequence_matches() {
        let apps = entries(&["Visual Studio Code", "Safari", "Notes"]);
        assert_eq!(names(&rank_plain(&apps, "vsc")), ["Visual Studio Code"]);
    }

    #[test]
    fn prefix_ranks_above_scattered() {
        let apps = entries(&["Alternative Remote", "Terminal"]);
        assert_eq!(
            names(&rank_plain(&apps, "term")),
            ["Terminal", "Alternative Remote"]
        );
    }

    #[test]
    fn case_insensitive() {
        let apps = entries(&["Safari"]);
        assert_eq!(names(&rank_plain(&apps, "SAF")), ["Safari"]);
    }

    #[test]
    fn no_match_is_empty() {
        let apps = entries(&["Safari", "Notes"]);
        assert!(rank_plain(&apps, "zzz").is_empty());
    }

    #[test]
    fn ties_prefer_shorter_name() {
        let apps = entries(&["Notes Pro", "Notes"]);
        assert_eq!(names(&rank_plain(&apps, "notes")), ["Notes", "Notes Pro"]);
    }

    #[test]
    fn empty_query_is_alphabetical() {
        let apps = entries(&["safari", "Calculator", "Notes"]);
        assert_eq!(
            names(&rank_plain(&apps, "  ")),
            ["Calculator", "Notes", "safari"]
        );
    }

    #[test]
    fn capped_at_max_results() {
        let owned: Vec<String> = (0..120).map(|i| format!("App {i:03}")).collect();
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        let apps = entries(&refs);
        assert_eq!(rank_plain(&apps, "app").len(), MAX_RESULTS);
        assert_eq!(rank_plain(&apps, "").len(), MAX_RESULTS);
    }

    #[test]
    fn frequently_used_wins_among_similar_matches() {
        let apps = entries(&["Notes", "Notion"]);
        assert_eq!(names(&rank_plain(&apps, "no")), ["Notes", "Notion"]);
        // Even a single recent launch (frecency 4) is enough to reorder equal matches.
        assert_eq!(
            names(&with_usage(&apps, "no", &[("Notion", 4.0)])),
            ["Notion", "Notes"]
        );
        assert_eq!(
            names(&with_usage(&apps, "no", &[("Notion", 1_000.0)])),
            ["Notion", "Notes"]
        );
    }

    #[test]
    fn usage_does_not_beat_clearly_better_match() {
        let apps = entries(&["Alternative Remote", "Terminal"]);
        // Far beyond any realistic frecency: the boost is capped.
        assert_eq!(
            names(&with_usage(&apps, "term", &[("Alternative Remote", 1e9)])),
            ["Terminal", "Alternative Remote"]
        );
    }

    #[test]
    fn empty_query_lists_frecent_first_then_alphabetical() {
        let apps = entries(&["Calculator", "Notes", "Safari", "Terminal", "Mail"]);
        assert_eq!(
            names(&with_usage(
                &apps,
                "",
                &[("Safari", 2.0), ("Terminal", 8.0), ("Mail", 2.0)]
            )),
            ["Terminal", "Mail", "Safari", "Calculator", "Notes"]
        );
    }
}
