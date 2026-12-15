//! What a search finds as the user types, best first: one order for every search the app has.

/// The rows `query` finds, by index, best first: a name it starts, a word of a name it starts, a name holding it, another
/// of the row's words holding it, its English holding it; a lower `tier` first among equals, then in order. None for a
/// blank query. `key`: a row's text in lower case (its name, then its other words, a line each), the same in English
/// (empty while English is the language), and its tier.
pub fn rank<T>(rows: &[T], query: &str, key: impl Fn(&T) -> (&str, &str, u8)) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let class = |search: &str, english: &str| {
        let (name, terms) = search.split_once('\n').unwrap_or((search, ""));
        if name.starts_with(&query) {
            Some(0)
        } else if name.split(|c: char| !c.is_alphanumeric()).any(|word| word.starts_with(&query)) {
            Some(1)
        } else if name.contains(&query) {
            Some(2)
        } else if terms.contains(&query) {
            Some(3)
        } else {
            english.contains(&query).then_some(4)
        }
    };
    let mut ranked: Vec<(u8, u8, usize)> = rows
        .iter()
        .enumerate()
        .filter_map(|(at, row)| {
            let (search, english, tier) = key(row);
            Some((class(search, english)?, tier, at))
        })
        .collect();
    ranked.sort_unstable();
    ranked.into_iter().map(|(.., at)| at).collect()
}

#[cfg(test)]
mod tests {
    fn rank(rows: &[(&str, &str, u8)], query: &str) -> Vec<usize> {
        super::rank(rows, query, |&(search, english, tier)| (search, english, tier))
    }

    #[test]
    fn a_name_it_starts_ranks_over_a_word_a_word_over_a_part_and_another_name_last() {
        let rows = [
            ("gears 5", "", 1),
            ("gears of war 4\ngow4\ngears 4", "", 1),
            ("hogwarts legacy", "", 1),
            ("war gears", "", 1),
            ("alpha\nwar", "", 1),
        ];
        assert_eq!(rank(&rows, "gears"), [0, 1, 3]);
        assert_eq!(rank(&rows, "war"), [3, 1, 2, 4]);
        assert_eq!(rank(&rows, "gow"), [1]);
        assert_eq!(rank(&rows, "  "), Vec::<usize>::new());
    }

    #[test]
    fn a_lower_tier_comes_first_among_equals() {
        let rows = [("doom", "", 2), ("doom eternal", "", 0)];
        assert_eq!(rank(&rows, "DOOM"), [1, 0]);
    }

    #[test]
    fn english_comes_after_every_word_in_the_language() {
        let rows = [("прокси", "proxy", 0), ("язык\nпрокси сервера", "language", 1), ("трей", "close to tray\nproxy", 0)];
        assert_eq!(rank(&rows, "прокси"), [0, 1]);
        assert_eq!(rank(&rows, "proxy"), [0, 2]);
    }
}
