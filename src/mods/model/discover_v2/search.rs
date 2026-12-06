//! Discover's search: the sort, the filters, matching a query and ranking cards.
use super::*;
use std::ops::Range;

/// How Discover orders matching mods.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::mods) enum V2Sort {
    #[default]
    Relevance,
    Updated,
    Downloads,
    Name,
}

impl V2Sort {
    pub(in crate::mods) const ALL: [V2Sort; 4] = [
        V2Sort::Relevance,
        V2Sort::Updated,
        V2Sort::Downloads,
        V2Sort::Name,
    ];

    pub(in crate::mods) fn label(self) -> &'static str {
        match self {
            V2Sort::Relevance => tr("Relevance"),
            V2Sort::Updated => tr("Recently updated"),
            V2Sort::Downloads => tr("Most downloaded"),
            V2Sort::Name => tr("Name"),
        }
    }
}

/// Active Discover filters. `show_all` defaults to `false`: only mods with a fitting release for
/// the selected profile's exact build are shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::mods) struct V2Filters {
    pub(in crate::mods) text: String,
    pub(in crate::mods) category: Option<String>,
    pub(in crate::mods) show_all: bool,
    pub(in crate::mods) sort: V2Sort,
}

pub(in crate::mods) fn query_words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

/// All case-insensitive matches as merged byte ranges in the original text. A word of one
/// letter marks nothing: it would light up most of the page.
pub(in crate::mods) fn match_ranges(text: &str, words: &[String]) -> Vec<Range<usize>> {
    let words: Vec<_> = words
        .iter()
        .filter(|word| word.chars().nth(1).is_some())
        .map(|word| word.to_lowercase())
        .collect();
    if words.is_empty() {
        return Vec::new();
    }

    // Use the catalogue's lowercase spelling, including contextual Greek sigma. Map each
    // lowercase byte to its original character because lowercasing can expand a character.
    let lowercase = text.to_lowercase();
    let original: Vec<_> = text
        .char_indices()
        .flat_map(|(start, ch)| {
            let len = ch.to_lowercase().map(char::len_utf8).sum();
            std::iter::repeat_n(start..start + ch.len_utf8(), len)
        })
        .collect();
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (start, _) in lowercase.char_indices() {
        let Some(len) = words
            .iter()
            .filter(|word| lowercase[start..].starts_with(word.as_str()))
            .map(String::len)
            .max()
        else {
            continue;
        };
        let range = original[start].start..original[start + len - 1].end;
        if let Some(last) = ranges.last_mut().filter(|last| range.start <= last.end) {
            last.end = last.end.max(range.end);
        } else {
            ranges.push(range);
        }
    }
    ranges
}

pub(super) fn card_matches_query(card: &V2Card, words: &[String]) -> bool {
    words.iter().all(|w| {
        card.name_lc.contains(w)
            || card.slug_lc.contains(w)
            || card.mod_id_lc.contains(w)
            || card.summary_lc.contains(w)
            || card.authors_lc.contains(w)
            || card.repo_lc.contains(w)
            || card.categories_lc.iter().any(|c| c.contains(w))
            || card.description_lc.contains(w)
    })
}

fn relevance_score(card: &V2Card, full_query: &str, words: &[String]) -> u32 {
    if words.is_empty() {
        return 0;
    }
    let mut score: u32 = 0;
    if card.name_lc == full_query || card.mod_id_lc == full_query || card.slug_lc == full_query {
        score += 1000;
    } else if card.name_lc.starts_with(full_query) {
        score += 500;
    } else if card.name_lc.contains(full_query) {
        score += 250;
    }
    for word in words {
        if card
            .name_lc
            .split(|c: char| !c.is_alphanumeric())
            .any(|token| token == word)
        {
            score += 120;
        } else if card.name_lc.contains(word) {
            score += 80;
        }
        if card.mod_id_lc.contains(word) || card.slug_lc.contains(word) {
            score += 60;
        }
        if card.summary_lc.contains(word) {
            score += 30;
        }
        if card.authors_lc.contains(word) || card.repo_lc.contains(word) {
            score += 20;
        }
        if card.categories_lc.iter().any(|c| c.contains(word)) {
            score += 15;
        }
        if card.description_lc.contains(word) {
            score += 5;
        }
    }
    score
}

/// Indices into `cards` matching `filters`, ordered by `filters.sort`.
pub(in crate::mods) fn discover(cards: &[V2Card], filters: &V2Filters) -> Vec<usize> {
    let words = query_words(&filters.text);
    let matching = cards
        .iter()
        .enumerate()
        .filter(|(_, c)| filters.show_all || c.fit.fits())
        .filter(|(_, c)| {
            filters
                .category
                .as_ref()
                .is_none_or(|k| c.categories.contains(k))
        })
        .filter(|(_, c)| card_matches_query(c, &words))
        .map(|(i, _)| i);
    sort_discover(cards, filters, &words, matching)
}

/// Sorts visible cards by the selected tile's own metadata.
pub(in crate::mods) fn sort_discover(
    cards: &[V2Card],
    filters: &V2Filters,
    words: &[String],
    matching: impl IntoIterator<Item = usize>,
) -> Vec<usize> {
    let full_query = filters.text.trim().to_lowercase();
    let mut scored: Vec<_> = matching
        .into_iter()
        .map(|i| (i, relevance_score(&cards[i], &full_query, words)))
        .collect();
    scored.sort_by(|&(ai, ascore), &(bi, bscore)| {
        let (a, b) = (&cards[ai], &cards[bi]);
        match filters.sort {
            V2Sort::Relevance => bscore
                .cmp(&ascore)
                .then_with(|| {
                    if !words.is_empty() {
                        b.fit.fits().cmp(&a.fit.fits())
                    } else {
                        Ordering::Equal
                    }
                })
                .then_with(|| b.updated.cmp(&a.updated))
                .then_with(|| a.name_lc.cmp(&b.name_lc))
                .then_with(|| a.id.cmp(&b.id)),
            V2Sort::Updated => b
                .updated
                .cmp(&a.updated)
                .then_with(|| a.name_lc.cmp(&b.name_lc))
                .then_with(|| a.id.cmp(&b.id)),
            // Most first. `None` orders below every count, so a mod the registry has no count
            // for goes last.
            V2Sort::Downloads => b
                .downloads
                .cmp(&a.downloads)
                .then_with(|| a.name_lc.cmp(&b.name_lc))
                .then_with(|| a.id.cmp(&b.id)),
            V2Sort::Name => a.name_lc.cmp(&b.name_lc).then_with(|| a.id.cmp(&b.id)),
        }
    });
    scored.into_iter().map(|(i, _)| i).collect()
}

/// How many mods `matching` holds, and how many of those fit the selected build. A project
/// counts once per in-game mod ID, even when several ports match.
pub(in crate::mods) fn distinct_mod_count(cards: &[V2Card], matching: &[usize]) -> (usize, usize) {
    let mut fits: HashMap<&str, bool> = HashMap::new();
    for &i in matching {
        let card = &cards[i];
        *fits.entry(card.mod_id_lc.as_str()).or_insert(false) |= card.fit.fits();
    }
    let total = fits.len();
    let fitting = fits.values().filter(|fits| **fits).count();
    (total, fitting)
}

/// How many mods match the active text and category filters but do not fit the selected build,
/// each in-game mod ID once.
pub(in crate::mods) fn hidden_other_build_count(cards: &[V2Card], filters: &V2Filters) -> usize {
    let words = query_words(&filters.text);
    cards
        .iter()
        .filter(|c| !c.fit.fits())
        .filter(|c| {
            filters
                .category
                .as_ref()
                .is_none_or(|k| c.categories.contains(k))
        })
        .filter(|c| card_matches_query(c, &words))
        .map(|c| c.mod_id_lc.as_str())
        .collect::<HashSet<_>>()
        .len()
}

/// How many cards each of `categories` holds under `filters`, its own category pick aside: what the
/// filter column counts beside each category, so a count never changes with the pick.
pub(in crate::mods) fn category_counts(
    cards: &[V2Card],
    categories: &[String],
    filters: &V2Filters,
) -> Vec<(String, usize)> {
    let words = query_words(&filters.text);
    let kept: Vec<&V2Card> = cards
        .iter()
        .filter(|c| filters.show_all || c.fit.fits())
        .filter(|c| card_matches_query(c, &words))
        .collect();
    categories
        .iter()
        .map(|k| {
            let n = kept
                .iter()
                .filter(|c| c.categories.contains(k))
                .map(|c| c.mod_id_lc.as_str())
                .collect::<HashSet<_>>()
                .len();
            (k.clone(), n)
        })
        .collect()
}
