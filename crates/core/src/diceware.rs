//! Diceware words from the EFF large wordlist (7,776 words, one per roll of five dice; CC BY 3.0 US,
//! see `assets/wordlists/NOTICE.md`). Each word adds log2(7776) ≈ 12.92 bits.
//!
//! Words come from three sources: the OS random source, physical dice typed by the user, or a
//! deterministic stream (rebuilt passwords, `rebuild.rs`). All draws are uniform (rejection sampling).

use std::sync::OnceLock;

use serde::Serialize;

use crate::{Error, Result};

const LIST: &str = include_str!("../assets/wordlists/eff_large_wordlist.txt");

/// Number of words in the list (6^5).
pub const LIST_SIZE: u32 = 7776;
pub const MIN_WORDS: usize = 3;
pub const MAX_WORDS: usize = 12;

pub fn words() -> &'static [&'static str] {
    static WORDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    WORDS.get_or_init(|| {
        LIST.lines()
            .filter_map(|l| l.split('\t').nth(1))
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .collect()
    })
}

/// Entropy in bits of `n` words drawn uniformly from the list.
pub fn bits(n: usize) -> f64 {
    n as f64 * f64::from(LIST_SIZE).log2()
}

/// A source of uniform integers.
pub trait Draw {
    /// 4 fresh bytes.
    fn next_u32(&mut self) -> u32;

    /// A uniform value in `0..n` (`n > 0`). Values at or above the largest multiple of `n` are thrown
    /// away and drawn again, so no outcome is favoured.
    fn below(&mut self, n: u32) -> u32 {
        assert!(n > 0);
        let limit = u32::MAX - (u32::MAX % n + 1) % n;
        loop {
            let v = self.next_u32();
            if v <= limit {
                return v % n;
            }
        }
    }
}

/// The operating system's random source.
pub struct OsDraw;

impl Draw for OsDraw {
    fn next_u32(&mut self) -> u32 {
        u32::from_le_bytes(crate::crypto::random_bytes::<4>())
    }
}

/// One word and the five dice faces (1-6) that pick it.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RolledWord {
    pub word: String,
    pub dice: [u8; 5],
}

/// The dice faces for a list index: its base-6 digits plus one, most significant first.
pub fn dice_of(index: u32) -> [u8; 5] {
    let mut d = [0u8; 5];
    let mut v = index;
    for slot in d.iter_mut().rev() {
        *slot = u8::try_from(v % 6).expect("below 6") + 1;
        v /= 6;
    }
    d
}

pub fn rolled(index: u32) -> RolledWord {
    RolledWord {
        word: words()[index as usize].to_string(),
        dice: dice_of(index),
    }
}

/// `n` words from any draw source.
pub fn draw_words(n: usize, src: &mut impl Draw) -> Result<Vec<RolledWord>> {
    if !(MIN_WORDS..=MAX_WORDS).contains(&n) {
        return Err(Error::Invalid(format!(
            "a phrase has {MIN_WORDS} to {MAX_WORDS} words"
        )));
    }
    Ok((0..n).map(|_| rolled(src.below(LIST_SIZE))).collect())
}

/// `n` words from the OS random source.
pub fn generate(n: usize) -> Result<Vec<RolledWord>> {
    draw_words(n, &mut OsDraw)
}

/// Words from physical dice: groups of five faces 1-6, e.g. "16655 25136". Any non-digit separates.
pub fn from_rolls(input: &str) -> Result<Vec<RolledWord>> {
    let digits: Vec<u8> = input
        .chars()
        .filter(char::is_ascii_digit)
        .map(|c| u8::try_from(c.to_digit(10).expect("digit")).expect("small"))
        .collect();
    if digits.iter().any(|d| !(1..=6).contains(d)) {
        return Err(Error::Invalid("dice show 1 to 6 only".into()));
    }
    if digits.is_empty() || !digits.len().is_multiple_of(5) {
        return Err(Error::Invalid(format!(
            "each word needs five dice; you typed {} rolls",
            digits.len()
        )));
    }
    Ok(digits
        .chunks(5)
        .map(|c| {
            let index = c.iter().fold(0u32, |acc, d| acc * 6 + u32::from(d - 1));
            rolled(index)
        })
        .collect())
}

/// Lowercase, trimmed, single spaces: how a typed phrase is compared and derived.
pub fn normalize_phrase(phrase: &str) -> String {
    phrase
        .split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_list_is_the_eff_large_wordlist() {
        let w = words();
        assert_eq!(w.len(), LIST_SIZE as usize);
        assert_eq!(
            w.iter().collect::<HashSet<_>>().len(),
            LIST_SIZE as usize,
            "words are unique"
        );
        assert_eq!((w[0], w[LIST_SIZE as usize - 1]), ("abacus", "zoom"));
    }

    #[test]
    fn dice_map_to_the_published_list() {
        // The EFF file lines read "11111\tabacus" ... "66666\tzoom": our mapping must agree on every line.
        for (i, line) in LIST.lines().enumerate() {
            let (code, word) = line.split_once('\t').unwrap();
            let d = dice_of(u32::try_from(i).unwrap());
            assert_eq!(
                d.iter().map(|x| char::from(b'0' + x)).collect::<String>(),
                code
            );
            assert_eq!(from_rolls(code).unwrap()[0].word, word.trim());
        }
    }

    #[test]
    fn rolls_are_checked() {
        assert_eq!(
            from_rolls("11111 66666")
                .unwrap()
                .iter()
                .map(|w| w.word.as_str())
                .collect::<Vec<_>>(),
            ["abacus", "zoom"]
        );
        assert!(from_rolls("1111").is_err());
        assert!(from_rolls("11117").is_err());
        assert!(from_rolls("").is_err());
    }

    #[test]
    fn generate_counts_and_limits() {
        assert_eq!(generate(6).unwrap().len(), 6);
        assert!(generate(2).is_err() && generate(13).is_err());
    }

    #[test]
    fn entropy() {
        assert!((bits(6) - 77.55).abs() < 0.01);
    }

    #[test]
    fn normalize() {
        assert_eq!(normalize_phrase("  Apple   PIE\tzoom "), "apple pie zoom");
    }

    /// Chi-square over 777,600 draws: mean 7,775, sd ≈ 125. A biased modulo would sit near 30,000.
    #[test]
    fn every_word_is_equally_likely() {
        let draws = 777_600u32;
        let mut counts = vec![0u32; LIST_SIZE as usize];
        for _ in 0..draws {
            counts[OsDraw.below(LIST_SIZE) as usize] += 1;
        }
        let expected = f64::from(draws) / f64::from(LIST_SIZE);
        let chi2: f64 = counts
            .iter()
            .map(|&c| (f64::from(c) - expected).powi(2) / expected)
            .sum();
        assert!(chi2 < 7775.0 + 6.0 * 125.0, "chi-square {chi2:.0}");
    }

    #[test]
    fn below_limit_is_exact() {
        struct Fixed(Vec<u32>);
        impl Draw for Fixed {
            fn next_u32(&mut self) -> u32 {
                self.0.remove(0)
            }
        }
        // For n = 3: 2^32 % 3 = 1, so u32::MAX (the one extra value) must be rejected.
        let mut f = Fixed(vec![u32::MAX, 5]);
        assert_eq!(f.below(3), 2);
        // Powers of two reject nothing.
        let mut f = Fixed(vec![u32::MAX]);
        assert_eq!(f.below(4), 3);
    }
}
