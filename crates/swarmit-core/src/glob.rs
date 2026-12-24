//! Patterns of paths, and whether two of them can name one same file.
//!
//! Two packages may run together only when their paths can't meet, and both sides are
//! patterns, so the question is on patterns and not on files. `*` stays inside a name, `**`
//! crosses folders, a lone `*` means everything, and `folder/` means all it holds.

/// Whether some path is matched by both patterns.
pub(crate) fn overlap(a: &str, b: &str) -> bool {
    let (a, b) = (segments(a), segments(b));
    meet(&a, &b, |s| *s == "**", |x, y| names_meet(x, y))
}

/// Whether a file may be changed by what `touches` these patterns. No pattern sets no limit.
pub fn allows(touches: &[String], file: &str) -> bool {
    touches.is_empty() || touches.iter().any(|pattern| overlap(pattern, file))
}

/// How precise a pattern is: the characters it fixes. The most precise rule wins.
pub(crate) fn precision(pattern: &str) -> usize {
    pattern.chars().filter(|c| *c != '*').count()
}

fn segments(pattern: &str) -> Vec<&str> {
    if pattern == "*" {
        return vec!["**"];
    }
    let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
    let mut parts: Vec<&str> = pattern.split('/').collect();
    if parts.last() == Some(&"") {
        parts.pop();
        parts.push("**");
    }
    parts
}

fn names_meet(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    // Inside a name, `**` is no more than `*`.
    meet(&a, &b, |c| *c == '*', |x, y| x == y)
}

/// Whether two sequences with wildcards share a match. A wildcard stands for any run of
/// items, the empty one too. A table and not a recursion, so its cost is the product of the
/// lengths whatever the patterns.
fn meet<T>(a: &[T], b: &[T], wild: impl Fn(&T) -> bool, same: impl Fn(&T, &T) -> bool) -> bool {
    let width = b.len() + 1;
    // `table[i * width + j]`: the rest of `a` from `i` meets the rest of `b` from `j`.
    let mut table = vec![false; (a.len() + 1) * width];
    for i in (0..=a.len()).rev() {
        for j in (0..=b.len()).rev() {
            let at = |i: usize, j: usize| table[i * width + j];
            table[i * width + j] = match (a.get(i), b.get(j)) {
                (None, None) => true,
                (Some(x), None) => wild(x) && at(i + 1, j),
                (None, Some(y)) => wild(y) && at(i, j + 1),
                (Some(x), Some(y)) if wild(x) || wild(y) => at(i + 1, j) || at(i, j + 1),
                (Some(x), Some(y)) => same(x, y) && at(i + 1, j + 1),
            };
        }
    }
    table[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_that_can_name_one_file_meet() {
        for (a, b, expected) in [
            ("src/main.rs", "src/main.rs", true),
            ("src/main.rs", "src/lib.rs", false),
            ("crates/a/**", "crates/b/**", false),
            ("crates/**", "crates/b/src/lib.rs", true),
            ("crates/**", "docs/a.md", false),
            ("*", "any/where", true),
            ("*.md", "docs/a.md", false),
            ("**/*.md", "docs/a.md", true),
            ("**/*.md", "docs/**", true),
            ("**/*.md", "docs/*.rs", false),
            ("web/", "web/src/app.css", true),
            ("web/", "website/app.css", false),
            ("./web/**", "web/x", true),
            ("a*c", "ab*", true),
            ("a*c", "b*", false),
            ("a/*/c", "a/b/d", false),
        ] {
            assert_eq!(overlap(a, b), expected, "{a} and {b}");
            assert_eq!(overlap(b, a), expected, "{b} and {a}");
        }
    }

    #[test]
    fn a_hostile_pattern_costs_little() {
        let stars = "a*".repeat(400) + "b";
        assert!(!overlap(&stars, &("a*".repeat(400) + "c")));
    }
}
