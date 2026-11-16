use std::cmp::Ordering;

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use super::Command;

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

/// Keys of the Russian (ЙЦУКЕН) and the US (QWERTY) layouts, position by position.
const RU: &str = "ёйцукенгшщзхъфывапролджэячсмитьбю";
const EN: &str = "`qwertyuiop[]asdfghjkl;'zxcvbnm,.";

/// The query as if typed in the other keyboard layout (`еуд` → `tel`, `ntk` → `тел`), if that
/// changes anything. Letters keep their case.
fn other_layout(query: &str) -> Option<String> {
    let swap = |c: char| {
        let lower = c.to_lowercase().next().unwrap_or(c);
        let mapped = RU
            .chars()
            .zip(EN.chars())
            .find_map(|(ru, en)| {
                if lower == ru {
                    Some(en)
                } else if lower == en {
                    Some(ru)
                } else {
                    None
                }
            })
            .unwrap_or(lower);
        if c.is_uppercase() {
            mapped.to_uppercase().next().unwrap_or(mapped)
        } else {
            mapped
        }
    };
    let swapped: String = query.chars().map(swap).collect();
    (swapped != query).then_some(swapped)
}

fn by_name(a: &Command, b: &Command) -> Ordering {
    a.title.to_lowercase().cmp(&b.title.to_lowercase())
}

/// Fuzzy-ranks `entries` (expected sorted by title) against `query`, using `frecency(id)`
/// (0 when there is no history) to favor frequently and recently used apps.
///
/// Query: match score × bounded usage boost desc, then shorter name, then name A–Z. The query also
/// matches as if typed in the other keyboard layout (Russian ↔ US); the better score counts.
/// Empty query: apps with usage by frecency desc (ties A–Z), then the rest A–Z.
/// At most [`MAX_RESULTS`] entries.
pub fn rank<'a>(
    entries: &'a [Command],
    query: &str,
    frecency: impl Fn(&str) -> f64,
) -> Vec<&'a Command> {
    rank_associated(entries, query, frecency, None)
}

pub fn rank_associated<'a>(
    entries: &'a [Command],
    query: &str,
    frecency: impl Fn(&str) -> f64,
    associated: Option<&str>,
) -> Vec<&'a Command> {
    let query = query.trim();
    if query.is_empty() {
        let mut used: Vec<(f64, &Command)> = Vec::new();
        let mut rest: Vec<&Command> = Vec::new();
        for entry in entries {
            let f = frecency(&entry.id);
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

    let patterns: Vec<Pattern> = std::iter::once(query.to_owned())
        .chain(other_layout(query))
        .map(|q| Pattern::parse(&q, CaseMatching::Ignore, Normalization::Smart))
        .collect();
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = Vec::new();
    let mut scored: Vec<(f64, &Command)> = entries
        .iter()
        .filter_map(|entry| {
            let score = patterns
                .iter()
                .filter_map(|p| p.score(Utf32Str::new(&entry.title, &mut buf), &mut matcher))
                .max();
            let score = match score {
                Some(score) => score,
                None if associated == Some(entry.id.as_str()) => 0,
                None => return None,
            };
            Some((f64::from(score) * boost(frecency(&entry.id)), entry))
        })
        .collect();

    scored.sort_by(|(sa, a), (sb, b)| {
        (associated == Some(b.id.as_str()))
            .cmp(&(associated == Some(a.id.as_str())))
            .then_with(|| sb.total_cmp(sa))
            .then_with(|| a.title.chars().count().cmp(&b.title.chars().count()))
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

    fn entries(names: &[&str]) -> Vec<Command> {
        let mut v: Vec<Command> = names
            .iter()
            .map(|n| Command {
                id: format!("/Applications/{n}.app"),
                title: (*n).to_owned(),
                subtitle: "Application",
                icon: String::new(),
                file: None,
                actions: Vec::new(),
                shortcut: None,
                running: false,
                card: None,
            })
            .collect();
        v.sort_by_key(|a| a.title.to_lowercase());
        v
    }

    fn rank_plain<'a>(apps: &'a [Command], query: &str) -> Vec<&'a Command> {
        rank(apps, query, |_| 0.0)
    }

    fn with_usage<'a>(apps: &'a [Command], query: &str, usage: &[(&str, f64)]) -> Vec<&'a Command> {
        rank(apps, query, |path| {
            usage
                .iter()
                .find(|(n, _)| format!("/Applications/{n}.app") == path)
                .map_or(0.0, |(_, f)| *f)
        })
    }

    fn names<'a>(ranked: &[&'a Command]) -> Vec<&'a str> {
        ranked.iter().map(|e| e.title.as_str()).collect()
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
    fn matches_in_the_other_keyboard_layout() {
        let apps = entries(&["Telegram", "Safari", "Терминал"]);
        assert_eq!(names(&rank_plain(&apps, "еуд")), ["Telegram"]);
        assert_eq!(names(&rank_plain(&apps, "Ыфа")), ["Safari"]);
        assert_eq!(names(&rank_plain(&apps, "nthv")), ["Терминал"]);
        assert_eq!(other_layout("123"), None);
        assert_eq!(other_layout("ЕУД"), Some("TEL".to_owned()));
    }

    #[test]
    fn no_match_is_empty() {
        let apps = entries(&["Safari", "Notes"]);
        assert!(rank_plain(&apps, "zzz").is_empty());
    }

    #[test]
    fn associated_command_leads_even_when_its_name_no_longer_matches() {
        let apps = entries(&["Terminal", "Activity Monitor"]);
        let results = rank_associated(
            &apps,
            "term",
            |_| 0.0,
            Some("/Applications/Activity Monitor.app"),
        );
        assert_eq!(names(&results), ["Activity Monitor", "Terminal"]);
        assert_eq!(
            names(&rank_associated(&apps, "term", |_| 0.0, Some("missing"))),
            ["Terminal"]
        );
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
