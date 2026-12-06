//! Rebuilt passwords: an entry stores a recipe, never the password. The password is a pure function
//! of the vault seed, the site, the login, the counter and the recipe:
//!
//! `key = BLAKE3 derive_key("talus/site/v1", seed)`, then a keyed BLAKE3 XOF over a length-prefixed
//! encoding of the inputs gives an endless byte stream, and uniform draws from it pick the words or
//! characters. The same inputs always give the same password; changing any one gives an unrelated one.

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::crypto::Key;
use crate::diceware::{self, Draw};
use crate::{Error, Result};

pub const SYMBOLS: &str = "!#$%&*+-=?@^_~";
const LOWER: &str = "abcdefghijkmnopqrstuvwxyz"; // no l (looks like 1)
const UPPER: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ"; // no I, O
const DIGITS: &str = "23456789"; // no 0, 1

/// How a password is made. Words are the default; characters are for sites with strict rules.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Recipe {
    Words {
        count: u8,
        separator: String,
        /// Capitalize the first letter of each word.
        capitalize: bool,
        /// Append two digits.
        digits: bool,
        /// Append one symbol.
        symbol: bool,
    },
    Chars {
        length: u8,
        lower: bool,
        upper: bool,
        digits: bool,
        symbols: bool,
    },
}

impl Default for Recipe {
    fn default() -> Self {
        Recipe::Words {
            count: 5,
            separator: "-".into(),
            capitalize: true,
            digits: true,
            symbol: false,
        }
    }
}

impl Recipe {
    pub fn check(&self) -> Result<()> {
        match self {
            Recipe::Words {
                count, separator, ..
            } => {
                if !(diceware::MIN_WORDS..=diceware::MAX_WORDS).contains(&usize::from(*count)) {
                    return Err(Error::Invalid(format!(
                        "a word password has {} to {} words",
                        diceware::MIN_WORDS,
                        diceware::MAX_WORDS
                    )));
                }
                if separator.chars().count() > 1 || separator.chars().any(|c| c.is_alphanumeric()) {
                    return Err(Error::Invalid(
                        "the separator is one symbol, a space, or nothing".into(),
                    ));
                }
            }
            Recipe::Chars { length, .. } => {
                if !(8..=128).contains(length) {
                    return Err(Error::Invalid(
                        "a character password has 8 to 128 characters".into(),
                    ));
                }
                if self.alphabet().is_empty() {
                    return Err(Error::Invalid("pick at least one kind of character".into()));
                }
            }
        }
        Ok(())
    }

    fn sets(&self) -> Vec<&'static str> {
        match self {
            Recipe::Chars {
                lower,
                upper,
                digits,
                symbols,
                ..
            } => [
                (*lower, LOWER),
                (*upper, UPPER),
                (*digits, DIGITS),
                (*symbols, SYMBOLS),
            ]
            .into_iter()
            .filter(|(on, _)| *on)
            .map(|(_, s)| s)
            .collect(),
            Recipe::Words { .. } => Vec::new(),
        }
    }

    fn alphabet(&self) -> Vec<char> {
        self.sets().concat().chars().collect()
    }

    /// Entropy in bits of a password made by this recipe (an upper bound for chars, where the
    /// "one of each kind" rule removes a small share of outcomes).
    pub fn bits(&self) -> f64 {
        match self {
            Recipe::Words {
                count,
                digits,
                symbol,
                ..
            } => {
                diceware::bits(usize::from(*count))
                    + if *digits { 100f64.log2() } else { 0.0 }
                    + if *symbol {
                        (SYMBOLS.len() as f64).log2()
                    } else {
                        0.0
                    }
            }
            Recipe::Chars { length, .. } => {
                f64::from(*length) * (self.alphabet().len() as f64).log2()
            }
        }
    }
}

/// What one entry's password depends on, apart from the seed.
pub struct Inputs<'a> {
    pub site: &'a str,
    pub login: &'a str,
    pub counter: u32,
    pub recipe: &'a Recipe,
}

/// Site and login are compared without case or outer spaces, so "GitHub.com " and "github.com" agree.
pub fn canonical(s: &str) -> String {
    s.trim().to_lowercase()
}

struct Xof(blake3::OutputReader);

impl Draw for Xof {
    fn next_u32(&mut self) -> u32 {
        let mut b = [0u8; 4];
        self.0.fill(&mut b);
        u32::from_le_bytes(b)
    }
}

fn stream(seed: &Key, i: &Inputs<'_>) -> Xof {
    let key = seed.derive("talus/site/v1");
    let mut h = blake3::Hasher::new_keyed(&key.0);
    let recipe = serde_json::to_vec(i.recipe).expect("a recipe always serializes");
    for part in [
        canonical(i.site).as_bytes(),
        canonical(i.login).as_bytes(),
        &i.counter.to_le_bytes(),
        &recipe,
    ] {
        h.update(&(part.len() as u64).to_le_bytes());
        h.update(part);
    }
    Xof(h.finalize_xof())
}

/// The password for these inputs.
pub fn password(seed: &Key, i: &Inputs<'_>) -> Result<Zeroizing<String>> {
    i.recipe.check()?;
    if canonical(i.site).is_empty() {
        return Err(Error::Invalid(
            "an entry needs a site or a name to build its password".into(),
        ));
    }
    let mut src = stream(seed, i);
    Ok(Zeroizing::new(match i.recipe {
        Recipe::Words {
            count,
            separator,
            capitalize,
            digits,
            symbol,
        } => {
            let words = diceware::draw_words(usize::from(*count), &mut src)?;
            let mut out = words
                .iter()
                .map(|w| {
                    if *capitalize {
                        capitalized(&w.word)
                    } else {
                        w.word.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(separator);
            if *digits {
                out.push_str(&format!("{:02}", src.below(100)));
            }
            if *symbol {
                out.push(pick(SYMBOLS, &mut src));
            }
            out
        }
        Recipe::Chars { length, .. } => {
            let alphabet = i.recipe.alphabet();
            let sets = i.recipe.sets();
            // Draw whole candidates from the stream until one has every chosen kind of character.
            loop {
                let cand: String = (0..*length)
                    .map(|_| {
                        alphabet[src.below(u32::try_from(alphabet.len()).expect("small")) as usize]
                    })
                    .collect();
                if sets.iter().all(|s| cand.chars().any(|c| s.contains(c))) {
                    break cand;
                }
            }
        }
    }))
}

fn pick(set: &str, src: &mut impl Draw) -> char {
    let chars: Vec<char> = set.chars().collect();
    chars[src.below(u32::try_from(chars.len()).expect("small")) as usize]
}

fn capitalized(w: &str) -> String {
    let mut c = w.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn seed() -> Key {
        Key([9; 32])
    }

    fn pw(site: &str, login: &str, counter: u32, recipe: &Recipe) -> String {
        password(
            &seed(),
            &Inputs {
                site,
                login,
                counter,
                recipe,
            },
        )
        .unwrap()
        .to_string()
    }

    #[test]
    fn same_inputs_same_password_and_known_answer() {
        let r = Recipe::default();
        let a = pw("github.com", "ana@example.org", 0, &r);
        assert_eq!(a, pw(" GitHub.com ", "ANA@example.org", 0, &r));
        // A known answer pins the derivation: if this changes, every user's passwords change.
        assert_eq!(a, KNOWN, "derivation changed");
    }

    // Pinned on 2026-12-06 (seed [9; 32], default recipe). Never change it without a migration.
    const KNOWN: &str = "Ninetieth-External-Expiring-Tragedy-Concrete49";

    #[test]
    fn any_input_change_gives_another_password() {
        let r = Recipe::default();
        let base = pw("github.com", "ana", 0, &r);
        assert_ne!(base, pw("gitlab.com", "ana", 0, &r));
        assert_ne!(base, pw("github.com", "bob", 0, &r));
        assert_ne!(base, pw("github.com", "ana", 1, &r));
        assert_ne!(
            base,
            pw(
                "github.com",
                "ana",
                0,
                &Recipe::Words {
                    count: 5,
                    separator: ".".into(),
                    capitalize: true,
                    digits: true,
                    symbol: false
                }
            )
        );
        assert_ne!(
            base,
            password(
                &Key([8; 32]),
                &Inputs {
                    site: "github.com",
                    login: "ana",
                    counter: 0,
                    recipe: &r
                }
            )
            .unwrap()
            .to_string()
        );
    }

    #[test]
    fn site_is_required_and_recipes_checked() {
        let r = Recipe::default();
        assert!(
            password(
                &seed(),
                &Inputs {
                    site: "  ",
                    login: "",
                    counter: 0,
                    recipe: &r
                }
            )
            .is_err()
        );
        let bad = Recipe::Chars {
            length: 4,
            lower: true,
            upper: false,
            digits: false,
            symbols: false,
        };
        assert!(bad.check().is_err());
        let none = Recipe::Chars {
            length: 20,
            lower: false,
            upper: false,
            digits: false,
            symbols: false,
        };
        assert!(none.check().is_err());
        let sep = Recipe::Words {
            count: 5,
            separator: "ab".into(),
            capitalize: false,
            digits: false,
            symbol: false,
        };
        assert!(sep.check().is_err());
    }

    #[test]
    fn bits_are_right() {
        let r = Recipe::Words {
            count: 6,
            separator: " ".into(),
            capitalize: false,
            digits: false,
            symbol: false,
        };
        assert!((r.bits() - 77.55).abs() < 0.01);
        let c = Recipe::Chars {
            length: 20,
            lower: true,
            upper: true,
            digits: true,
            symbols: true,
        };
        assert!(c.bits() > 120.0);
    }

    /// Characters: uniform over the alphabet (chi-square on 71 symbols over many passwords).
    #[test]
    fn chars_are_uniform() {
        let r = Recipe::Chars {
            length: 64,
            lower: true,
            upper: true,
            digits: true,
            symbols: true,
        };
        let alphabet = r.alphabet();
        let mut counts = std::collections::HashMap::new();
        for counter in 0..2000u32 {
            for c in pw("example.org", "u", counter, &r).chars() {
                *counts.entry(c).or_insert(0u32) += 1;
            }
        }
        let n = 2000.0 * 64.0;
        let k = alphabet.len() as f64;
        let e = n / k;
        let chi2: f64 = alphabet
            .iter()
            .map(|c| (f64::from(*counts.get(c).unwrap_or(&0)) - e).powi(2) / e)
            .sum();
        // df = k-1 = 70, sd ≈ 11.8; allow 6 sd.
        assert!(chi2 < 70.0 + 6.0 * 11.9, "chi-square {chi2:.1}");
    }

    proptest! {
        #[test]
        fn words_recipe_shape(site in "[a-z]{1,12}\\.com", login in "[a-z]{0,8}", counter in 0u32..1000, count in 3u8..=12, cap: bool, digits: bool, symbol: bool) {
            let r = Recipe::Words { count, separator: "-".into(), capitalize: cap, digits, symbol };
            let p = pw(&site, &login, counter, &r);
            prop_assert_eq!(&p, &pw(&site, &login, counter, &r));
            let mut body = p.as_str();
            if symbol { body = &body[..body.len() - 1]; }
            if digits { prop_assert!(body[body.len()-2..].chars().all(|c| c.is_ascii_digit())); body = &body[..body.len() - 2]; }
            let parts: Vec<&str> = body.split('-').collect();
            // Some EFF words contain '-', so there may be more parts, never fewer.
            prop_assert!(parts.len() >= usize::from(count));
        }

        #[test]
        fn chars_recipe_shape(site in "[a-z]{1,12}", counter in 0u32..1000, length in 8u8..=64, lower: bool, upper: bool, digits: bool, symbols: bool) {
            prop_assume!(lower || upper || digits || symbols);
            let r = Recipe::Chars { length, lower, upper, digits, symbols };
            let p = pw(&site, "x", counter, &r);
            prop_assert_eq!(p.chars().count(), usize::from(length));
            prop_assert!(p.chars().all(|c| r.alphabet().contains(&c)));
            for s in r.sets() { prop_assert!(p.chars().any(|c| s.contains(c))); }
        }
    }
}
