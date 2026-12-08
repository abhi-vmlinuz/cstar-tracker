use crate::model::Student;

// fzf v2 scoring constants (see fzf's algo.go).
const SCORE_MATCH: i64 = 16;
const SCORE_GAP_START: i64 = 3;
const SCORE_GAP_EXTENSION: i64 = 1;
const BONUS_BOUNDARY: i64 = 8;
const BONUS_CAMEL: i64 = 7;
const BONUS_CONSECUTIVE: i64 = 4;
const BONUS_FIRST_CHAR: i64 = 8;

/// Score one query token against a haystack using fzf's v2 bonuses:
/// word-boundary and first-character bonuses, a growing bonus for consecutive
/// matches, and penalties for gaps. `None` means the token does not match.
pub fn fzf_score(query: &str, haystack: &str) -> Option<i64> {
    let query: Vec<char> = query.to_uppercase().chars().collect();
    let hay: Vec<char> = haystack.chars().collect();
    let hay_upper: Vec<char> = haystack.to_uppercase().chars().collect();
    if query.is_empty() {
        return Some(0);
    }
    if query.len() > hay_upper.len() {
        return None;
    }

    const NONE: i64 = i64::MIN / 4;
    let mut previous = vec![NONE; hay_upper.len()];
    let mut previous_run = vec![0usize; hay_upper.len()];

    for (position, &query_char) in query.iter().enumerate() {
        let mut current = vec![NONE; hay_upper.len()];
        let mut current_run = vec![0usize; hay_upper.len()];

        for (index, &hay_char) in hay_upper.iter().enumerate() {
            if hay_char != query_char {
                continue;
            }
            let bonus = character_bonus(&hay, index);
            if position == 0 {
                current[index] = SCORE_MATCH + bonus - gap_penalty(index);
                current_run[index] = 1;
                continue;
            }

            let mut best = NONE;
            let mut best_run = 0usize;
            for previous_index in 0..index {
                if previous[previous_index] == NONE {
                    continue;
                }
                let gap = index - previous_index - 1;
                let mut score = previous[previous_index] + SCORE_MATCH + bonus;
                let mut run = 1usize;
                if gap == 0 {
                    run = previous_run[previous_index] + 1;
                    score += BONUS_CONSECUTIVE * run.min(4) as i64;
                } else {
                    score -= gap_penalty(gap);
                }
                if score > best {
                    best = score;
                    best_run = run;
                }
            }
            current[index] = best;
            current_run[index] = best_run;
        }

        previous = current;
        previous_run = current_run;
    }

    let best = previous.into_iter().max().unwrap_or(NONE);
    if best == NONE {
        None
    } else {
        Some(best)
    }
}

fn character_bonus(hay: &[char], index: usize) -> i64 {
    if index == 0 {
        return BONUS_BOUNDARY + BONUS_FIRST_CHAR;
    }
    let previous = hay[index - 1];
    let current = hay[index];
    if !previous.is_alphanumeric() {
        BONUS_BOUNDARY
    } else if (previous.is_lowercase() && current.is_uppercase())
        || previous.is_ascii_digit() != current.is_ascii_digit()
    {
        BONUS_CAMEL
    } else {
        0
    }
}

fn gap_penalty(gap: usize) -> i64 {
    if gap == 0 {
        0
    } else {
        SCORE_GAP_START + SCORE_GAP_EXTENSION * (gap as i64 - 1)
    }
}

fn normalize_tokens(input: &str) -> Vec<String> {
    input
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| token.to_uppercase())
        .collect()
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0usize; b.len() + 1];

    for (i, ca) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let substitution = if ca == cb { 0 } else { 1 };
            current[j + 1] = (previous[j + 1] + 1)
                .min(current[j] + 1)
                .min(previous[j] + substitution);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// Compare one query token against one name token.
fn token_score(query: &str, candidate: &str) -> i64 {
    if query == candidate {
        return 1000;
    }
    // Short tokens (initials like "S", "E") must not swallow long queries.
    if query.chars().count() >= 3 && candidate.starts_with(query) {
        // Short written form of a longer name: "Bhadra" -> "BHADRAPRIYA".
        return 800;
    }
    if candidate.chars().count() >= 3
        && candidate.chars().count() + 4 >= query.chars().count()
        && query.starts_with(candidate)
    {
        // Longer written form than the list: "johnson" -> "JOHN".
        return 600;
    }
    match levenshtein(query, candidate) {
        1 => 400,
        2 => 250,
        _ => 0,
    }
}

/// Average best-token score. Handles short forms ("Dieme", "Joe Paul",
/// "Siddharth") and small typos ("Siddharth" vs "SIDHARTH").
///
/// Matching walks the name left to right, so tokens used in written order win
/// over scattered matches, and skipped name tokens cost points.
pub fn similarity(query: &str, name: &str) -> i64 {
    const COVERAGE_BONUS: i64 = 200;
    const ADJACENT_BONUS: i64 = 100;
    const SKIP_PENALTY: i64 = 100;

    let query_tokens = normalize_tokens(query);
    let name_tokens = normalize_tokens(name);
    if query_tokens.is_empty() || name_tokens.is_empty() {
        return 0;
    }

    let mut total = 0i64;
    let mut cursor = 0usize;
    let mut previous: Option<usize> = None;
    let mut matched = 0;

    for query_token in &query_tokens {
        let mut best = (0i64, None);
        for (index, name_token) in name_tokens.iter().enumerate().skip(cursor) {
            let score = token_score(query_token, name_token);
            if score > best.0 {
                best = (score, Some(index));
            }
        }
        if best.0 == 0 {
            // Forgiving fallback: match out of order rather than miss.
            for (index, name_token) in name_tokens.iter().enumerate() {
                let score = token_score(query_token, name_token);
                if score > best.0 {
                    best = (score, Some(index));
                }
            }
        }
        let (score, position) = best;
        if score == 0 {
            continue;
        }

        total += score + COVERAGE_BONUS;
        if let Some(index) = position {
            if let Some(prev) = previous {
                if index == prev + 1 {
                    total += ADJACENT_BONUS;
                } else if index > prev + 1 {
                    total -= SKIP_PENALTY * (index - prev - 1) as i64;
                }
            }
            previous = Some(index);
            cursor = index + 1;
            matched += 1;
        }
    }

    if matched == 0 {
        return 0;
    }
    total / query_tokens.len() as i64
}

/// Score used while typing in the TUI. Whitespace-separated tokens each have
/// to match the name (or the roll number), in any order.
pub fn filter_score(query: &str, student: &Student) -> Option<i64> {
    let tokens: Vec<&str> = query
        .split_whitespace()
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.is_empty() {
        return Some(0);
    }

    let score_text = |haystack: &str| -> Option<i64> {
        let mut total = 0i64;
        for token in &tokens {
            total += fzf_score(token, haystack)?;
        }
        Some(total)
    };

    let by_name = score_text(&student.name);
    let by_roll = score_text(&student.roll()).map(|score| score - 4);
    match (by_name, by_roll) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResolveError {
    Missing,
    Ambiguous(Vec<usize>),
}

/// Resolve one written name to a single student.
pub fn resolve(students: &[Student], query: &str) -> Result<usize, ResolveError> {
    let mut scored: Vec<(i64, usize)> = students
        .iter()
        .enumerate()
        .map(|(index, student)| (similarity(query, &student.name), index))
        .filter(|(score, _)| *score >= 300)
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));

    let Some(&(best, best_index)) = scored.first() else {
        return Err(ResolveError::Missing);
    };
    let near: Vec<usize> = scored
        .iter()
        .filter(|(score, _)| best - *score < 150)
        .map(|(_, index)| *index)
        .collect();
    if near.len() > 1 {
        Err(ResolveError::Ambiguous(near))
    } else {
        Ok(best_index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Programme;

    fn student(name: &str, programme: Programme, number: usize) -> Student {
        Student {
            name: name.into(),
            programme,
            number,
            prefix: if programme == Programme::First { "MCA" } else { "MSC" }.into(),
        }
    }

    fn pool() -> Vec<Student> {
        vec![
            student("ATHUL JOHNSON", Programme::First, 18),
            student("ISHIMWE DIEME", Programme::First, 24),
            student("JOE PAUL BIJU", Programme::First, 25),
            student("ANGILA MARIA", Programme::First, 7),
            student("ANNA ROSE MARTIN", Programme::First, 9),
            student("SNEHA MARIA SAJU", Programme::First, 57),
            student("ATHUL JOHN JOSEPH", Programme::Second, 10),
            student("ANN MARY JAISON", Programme::Second, 7),
            student("SIDHARTH S", Programme::Second, 27),
        ]
    }

    #[test]
    fn short_forms_resolve_uniquely() {
        let pool = pool();
        for (query, expected) in [
            ("Dieme", "ISHIMWE DIEME"),
            ("Joe Paul", "JOE PAUL BIJU"),
            ("Siddharth", "SIDHARTH S"),
        ] {
            let index = resolve(&pool, query).expect(query);
            assert_eq!(pool[index].name, expected, "{query}");
        }
    }

    #[test]
    fn closer_literal_match_wins() {
        let pool = pool();
        let index = resolve(&pool, "Athul johnson").unwrap();
        assert_eq!(pool[index].name, "ATHUL JOHNSON");

        let index = resolve(&pool, "Ann maria").unwrap();
        assert_eq!(pool[index].name, "ANN MARY JAISON");
    }

    #[test]
    fn unknown_name_is_missing() {
        assert_eq!(resolve(&pool(), "Zzzzz"), Err(ResolveError::Missing));
    }

    #[test]
    fn tally_is_partial() {
        assert_eq!(similarity("Zzzzz", "ATHUL JOHNSON"), 0);
        assert!(filter_score("athul", &student("ATHUL JOHNSON", Programme::First, 18)).is_some());
    }

    #[test]
    fn filter_tolerates_typos_and_token_order() {
        let vincent = student("ABHISHEK VINCENT", Programme::First, 3);
        assert!(filter_score("abhisek", &vincent).is_some());
        assert!(filter_score("vin abhi", &vincent).is_some());
        assert!(filter_score("mca003", &vincent).is_some());
        assert!(filter_score("zzz", &vincent).is_none());
    }

    #[test]
    fn word_start_matches_rank_higher() {
        let at_start = fzf_score("son", "SONU").unwrap();
        let mid_word = fzf_score("son", "JOHNSON").unwrap();
        assert!(at_start > mid_word);
    }
}

