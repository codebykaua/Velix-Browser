//! What changed between two lists of lines, as `git diff` shows it. Pure, and never slow: two pages
//! that have nothing in common are answered as such, not compared for minutes.

use std::collections::HashMap;
use std::ops::Range;

use serde::Serialize;

/// Gaps between equal lines are compared line by line up to this many pairs.
const MOST_PAIRS: usize = 4_000_000;
/// Longest line in which the changed words are looked for.
const MOST_WORDS: usize = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Same,
    Removed,
    Added,
}

/// A run of lines: `old` and `new` are the same ones for [`Change::Same`], one is empty otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub change: Change,
    pub old: Range<usize>,
    pub new: Range<usize>,
}

/// How the first list becomes the second one. Removed lines stand before the added ones.
pub fn runs<T: Eq + std::hash::Hash>(old: &[T], new: &[T]) -> Vec<Run> {
    let mut numbers = HashMap::new();
    let mut number = |line| {
        let next = numbers.len() as u32;
        *numbers.entry(line).or_insert(next)
    };
    let a: Vec<u32> = old.iter().map(&mut number).collect();
    let b: Vec<u32> = new.iter().map(&mut number).collect();
    let mut pairs = Vec::new();
    common(&a, &b, 0, 0, &mut pairs);
    let mut out: Vec<Run> = Vec::new();
    let (mut i, mut j) = (0, 0);
    let mut add = |change, old: Range<usize>, new: Range<usize>| {
        if old.is_empty() && new.is_empty() {
            return;
        }
        match out.last_mut().filter(|run| run.change == change) {
            Some(run) => (run.old.end, run.new.end) = (old.end, new.end),
            None => out.push(Run { change, old, new }),
        }
    };
    for (x, y) in pairs.into_iter().chain([(a.len(), b.len())]) {
        add(Change::Removed, i..x, j..j);
        add(Change::Added, x..x, j..y);
        if x < a.len() {
            add(Change::Same, x..x + 1, y..y + 1);
        }
        (i, j) = (x + 1, y + 1);
    }
    out
}

/// Pairs of equal lines, in order. Lines that are there once on both sides hold the rest together
/// (the "patience" way: it doesn't line up empty words of unrelated parts).
fn common(a: &[u32], b: &[u32], at_a: usize, at_b: usize, out: &mut Vec<(usize, usize)>) {
    let start = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    out.extend((0..start).map(|i| (at_a + i, at_b + i)));
    let (a, b) = (&a[start..], &b[start..]);
    let (at_a, at_b) = (at_a + start, at_b + start);
    let end = a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count();
    let (tail_a, tail_b) = (a.len() - end, b.len() - end);
    let (a, b) = (&a[..tail_a], &b[..tail_b]);
    if !a.is_empty() && !b.is_empty() {
        let anchors = anchors(a, b);
        if anchors.is_empty() {
            if a.len() * b.len() <= MOST_PAIRS {
                longest(a, b, at_a, at_b, out);
            }
        } else {
            let (mut i, mut j) = (0, 0);
            for &(x, y) in &anchors {
                common(&a[i..x], &b[j..y], at_a + i, at_b + j, out);
                out.push((at_a + x, at_b + y));
                (i, j) = (x + 1, y + 1);
            }
            common(&a[i..], &b[j..], at_a + i, at_b + j, out);
        }
    }
    out.extend((0..end).map(|i| (at_a + tail_a + i, at_b + tail_b + i)));
}

/// Lines that both sides have exactly once, as many of them as are in the same order.
fn anchors(a: &[u32], b: &[u32]) -> Vec<(usize, usize)> {
    let mut seen: HashMap<u32, (usize, usize, usize, usize)> = HashMap::new();
    for (i, line) in a.iter().enumerate() {
        let e = seen.entry(*line).or_default();
        (e.0, e.1) = (e.0 + 1, i);
    }
    for (j, line) in b.iter().enumerate() {
        if let Some(e) = seen.get_mut(line) {
            (e.2, e.3) = (e.2 + 1, j);
        }
    }
    let mut once: Vec<(usize, usize)> = seen.values().filter(|e| e.0 == 1 && e.2 == 1).map(|e| (e.1, e.3)).collect();
    once.sort_unstable();
    // The longest part whose places in `b` grow.
    let mut ends: Vec<usize> = Vec::new();
    let mut before = vec![usize::MAX; once.len()];
    for (n, &(_, y)) in once.iter().enumerate() {
        let place = ends.partition_point(|&e| once[e].1 < y);
        if place > 0 {
            before[n] = ends[place - 1];
        }
        if place == ends.len() {
            ends.push(n);
        } else {
            ends[place] = n;
        }
    }
    let mut out = Vec::with_capacity(ends.len());
    let mut at = ends.last().copied().unwrap_or(usize::MAX);
    while at != usize::MAX {
        out.push(once[at]);
        at = before[at];
    }
    out.reverse();
    out
}

/// The longest common part of two short lists.
fn longest(a: &[u32], b: &[u32], at_a: usize, at_b: usize, out: &mut Vec<(usize, usize)>) {
    let wide = b.len() + 1;
    let mut lengths = vec![0u16; (a.len() + 1) * wide];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lengths[i * wide + j] = if a[i] == b[j] {
                lengths[(i + 1) * wide + j + 1].saturating_add(1)
            } else {
                lengths[(i + 1) * wide + j].max(lengths[i * wide + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            out.push((at_a + i, at_b + j));
            (i, j) = (i + 1, j + 1);
        } else if lengths[(i + 1) * wide + j] >= lengths[i * wide + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
}

/// A part of a line, and whether the other line has it too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part(pub String, pub bool);

/// The words that changed between two lines, or nothing when they have too little in common to be the
/// same line.
pub fn words(old: &str, new: &str) -> Option<(Vec<Part>, Vec<Part>)> {
    let (a, b) = (split_words(old), split_words(new));
    if a.len() > MOST_WORDS || b.len() > MOST_WORDS {
        return None;
    }
    let runs = runs(&a, &b);
    let is_word = |w: &&&str| w.chars().any(char::is_alphanumeric);
    let same: usize = runs.iter().filter(|r| r.change == Change::Same).map(|r| a[r.old.clone()].iter().filter(is_word).count()).sum();
    let most = a.iter().filter(is_word).count().max(b.iter().filter(is_word).count());
    if same * 3 < most || same == 0 {
        return None;
    }
    let side = |words: &[&str], of: fn(&Run) -> &Range<usize>, other: Change| {
        let mut parts: Vec<Part> = Vec::new();
        for run in runs.iter().filter(|r| r.change != other) {
            let text = words[of(run).clone()].concat();
            let both = run.change == Change::Same;
            match parts.last_mut().filter(|p| p.1 == both) {
                Some(part) => part.0.push_str(&text),
                None => parts.push(Part(text, both)),
            }
        }
        parts
    };
    Some((side(&a, |r| &r.old, Change::Added), side(&b, |r| &r.new, Change::Removed)))
}

/// Words, and what stands between them, letter by letter.
fn split_words(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_word = false;
    for (i, c) in line.char_indices() {
        let word = c.is_alphanumeric();
        if i > start && !(word && in_word) {
            out.push(&line[start..i]);
            start = i;
        }
        in_word = word;
    }
    if start < line.len() {
        out.push(&line[start..]);
    }
    out
}

/// Lines that were added and removed.
pub fn count(runs: &[Run]) -> (usize, usize) {
    let sum = |change, of: fn(&Run) -> &Range<usize>| runs.iter().filter(|r| r.change == change).map(|r| of(r).len()).sum();
    (sum(Change::Added, |r| &r.new), sum(Change::Removed, |r| &r.old))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `-old +new =same`, one word for each line.
    fn shown(old: &str, new: &str) -> String {
        let (a, b): (Vec<&str>, Vec<&str>) = (old.split_whitespace().collect(), new.split_whitespace().collect());
        let runs = runs(&a, &b);
        // Whatever it says, it has to lead from one to the other.
        let olds: Vec<&str> = runs.iter().filter(|r| r.change != Change::Added).flat_map(|r| a[r.old.clone()].to_vec()).collect();
        let news: Vec<&str> = runs.iter().filter(|r| r.change != Change::Removed).flat_map(|r| b[r.new.clone()].to_vec()).collect();
        assert_eq!((olds, news), (a.clone(), b.clone()));
        let line = |r: &Run| match r.change {
            Change::Same => format!("={}", a[r.old.clone()].join(" ")),
            Change::Removed => format!("-{}", a[r.old.clone()].join(" ")),
            Change::Added => format!("+{}", b[r.new.clone()].join(" ")),
        };
        runs.iter().map(line).collect::<Vec<_>>().join("; ")
    }

    #[test]
    fn lines_that_changed() {
        assert_eq!(shown("a b c", "a b c"), "=a b c");
        assert_eq!(shown("a b c", "a x c"), "=a; -b; +x; =c");
        assert_eq!(shown("", "a b"), "+a b");
        assert_eq!(shown("a b", ""), "-a b");
        assert_eq!(shown("", ""), "");
        assert_eq!(shown("a b c d e", "c d e a b"), "-a b; =c d e; +a b");
        assert_eq!(shown("x x y x x", "x x x y x"), "=x x; -y; =x; +y; =x");
        assert_eq!(shown("- a - b - c -", "- a - n - b - c -"), "=- a -; +n -; =b - c -");
    }

    #[test]
    fn any_two_lists_lead_from_one_to_the_other() {
        let mut seed = 1u32;
        let mut next = |n: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % n
        };
        for _ in 0..400 {
            let mut list = |n: u32| (0..next(24)).map(|_| next(n).to_string()).collect::<Vec<_>>().join(" ");
            let (old, new) = (list(6), list(6));
            shown(&old, &new);
        }
    }

    #[test]
    fn long_pages_without_anything_in_common_are_quick() {
        let old: Vec<String> = (0..9000).map(|i| (i % 7).to_string()).collect();
        let new: Vec<String> = (0..9000).map(|i| format!("n{}", i % 7)).collect();
        let started = std::time::Instant::now();
        assert_eq!(count(&runs(&old, &new)), (9000, 9000));
        assert!(started.elapsed().as_secs() < 2, "{:?}", started.elapsed());
    }

    #[test]
    fn words_that_changed_in_a_line() {
        let parts = |old, new| words(old, new).map(|(a, b)| (a.into_iter().filter(|p| !p.1).map(|p| p.0).collect::<Vec<_>>(), b.into_iter().filter(|p| !p.1).map(|p| p.0).collect::<Vec<_>>()));
        assert_eq!(parts("Price: 12.50 €", "Price: 13.50 €"), Some((vec!["12".into()], vec!["13".into()])));
        assert_eq!(parts("The café is open", "The café is closed"), Some((vec!["open".into()], vec!["closed".into()])));
        assert_eq!(parts("one two three", "four five six"), None);
        assert_eq!(parts("", "x"), None);
        let (old, new) = words("a b", "a c b").unwrap();
        assert_eq!(old.iter().map(|p| p.0.as_str()).collect::<String>(), "a b");
        assert_eq!(new.iter().map(|p| p.0.as_str()).collect::<String>(), "a c b");
    }
}
