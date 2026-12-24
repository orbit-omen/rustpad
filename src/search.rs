use crate::indexer::{IndexItem, ItemKind};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config as MatcherConfig, Matcher, Utf32Str};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchQuery<'a> {
    All(&'a str),
    Images(&'a str),
    Documents(&'a str),
    Web(&'a str),
}

pub fn parse_query(raw: &str) -> SearchQuery<'_> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("i:") {
        SearchQuery::Images(rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix("d:") {
        SearchQuery::Documents(rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix("g:") {
        SearchQuery::Web(rest.trim())
    } else if let Some(rest) = trimmed.strip_prefix('?') {
        SearchQuery::Web(rest.trim())
    } else {
        SearchQuery::All(trimmed)
    }
}

pub fn fuzzy_search<'a>(
    items: &'a [IndexItem],
    query: SearchQuery<'_>,
    limit: usize,
) -> Vec<&'a IndexItem> {
    let (needle, filter): (&str, Option<ItemKind>) = match query {
        SearchQuery::All(q) => (q, None),
        SearchQuery::Images(q) => (q, Some(ItemKind::Image)),
        SearchQuery::Documents(q) => (q, Some(ItemKind::Document)),
        SearchQuery::Web(_) => return Vec::new(),
    };

    if needle.is_empty() {
        return items
            .iter()
            .filter(|i| filter.is_none_or(|k| i.kind == k))
            .take(limit)
            .collect();
    }

    let mut matcher = Matcher::new(MatcherConfig::DEFAULT);
    let pattern = Pattern::parse(needle, CaseMatching::Ignore, Normalization::Smart);
    let mut buf = Vec::new();

    let mut scored: Vec<(u32, &IndexItem)> = items
        .iter()
        .filter(|i| filter.is_none_or(|k| i.kind == k))
        .filter_map(|item| {
            let haystack = Utf32Str::new(&item.name, &mut buf);
            let score = pattern.score(haystack, &mut matcher)?;
            Some((score, item))
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().take(limit).map(|(_, i)| i).collect()
}

/// Lightweight inline arithmetic evaluator supporting `+`, `-`, `*`, `/`.
pub fn eval_simple_math(input: &str) -> Option<f64> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() {
        return None;
    }
    let ops = ['+', '-', '*', '/'];
    for (i, ch) in cleaned.char_indices().skip(1) {
        if ops.contains(&ch) {
            let lhs: f64 = cleaned[..i].parse().ok()?;
            let rhs: f64 = cleaned[i + ch.len_utf8()..].parse().ok()?;
            return match ch {
                '+' => Some(lhs + rhs),
                '-' => Some(lhs - rhs),
                '*' => Some(lhs * rhs),
                '/' => {
                    if rhs == 0.0 {
                        None
                    } else {
                        Some(lhs / rhs)
                    }
                }
                _ => None,
            };
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_prefixes() {
        assert_eq!(parse_query("i: cat"), SearchQuery::Images("cat"));
        assert_eq!(parse_query("d: report"), SearchQuery::Documents("report"));
        assert_eq!(parse_query("g: rust"), SearchQuery::Web("rust"));
        assert_eq!(parse_query("? rust"), SearchQuery::Web("rust"));
        assert_eq!(parse_query("chrome"), SearchQuery::All("chrome"));
    }

    #[test]
    fn evaluates_simple_math() {
        assert_eq!(eval_simple_math("245 * 18"), Some(4410.0));
        assert_eq!(eval_simple_math("10 / 2"), Some(5.0));
        assert_eq!(eval_simple_math("10 / 0"), None);
        assert_eq!(eval_simple_math("chrome"), None);
    }
}
