//! Finding a phrase in a card's rules text while a game is played. The standard library
//! searches short phrases with vector instructions on desktop processors but not in the
//! web build, where the same searches took about a tenth of a game's time. `Txt` is a text
//! whose `contains` is quick there too, with the same answers.

/// A rules text whose `contains` uses `has_phrase`. Reads as a `str` otherwise.
#[derive(Clone, Copy)]
pub struct Txt<'a>(pub &'a str);

impl std::ops::Deref for Txt<'_> {
    type Target = str;
    fn deref(&self) -> &str {
        self.0
    }
}

impl Txt<'_> {
    /// The same answer as `str::contains`.
    #[inline]
    pub fn contains(self, phrase: impl AsRef<str>) -> bool {
        has_phrase(self.0, phrase.as_ref())
    }
}

/// The same answer as `text.contains(phrase)`.
#[inline]
pub fn has_phrase(text: &str, phrase: &str) -> bool {
    // (Beyond 32 bytes the standard search sets up a slower method first, at the price of
    // several whole searches of a card's text.)
    if cfg!(target_arch = "x86_64") && phrase.len() <= 32 {
        text.contains(phrase)
    } else {
        has_bytes(text.as_bytes(), phrase.as_bytes())
    }
}

/// Whether `n` is somewhere in `h`. Looks at eight places of `h` at a time: only where the
/// first and the last byte of `n` both fit is the whole of `n` compared.
fn has_bytes(h: &[u8], n: &[u8]) -> bool {
    const LOW: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let (Some(&first), Some(&last)) = (n.first(), n.last()) else {
        return true;
    };
    if h.len() < n.len() {
        return false;
    }
    // The places `n` can start at, and the bytes its last byte would be at.
    let starts = &h[..=h.len() - n.len()];
    let ends = &h[n.len() - 1..];
    let (firsts, lasts) = (LOW * first as u64, LOW * last as u64);
    let (mut a, mut b) = (starts.chunks_exact(8), ends.chunks_exact(8));
    let mut at = 0;
    for (x, y) in (&mut a).zip(&mut b) {
        let x = u64::from_le_bytes(x.try_into().unwrap());
        let y = u64::from_le_bytes(y.try_into().unwrap());
        // A zero byte is a place where both fit.
        let z = (x ^ firsts) | (y ^ lasts);
        // The high bit of every zero byte (a byte above one may be marked by mistake: the
        // comparison below decides).
        let mut hits = z.wrapping_sub(LOW) & !z & HIGH;
        while hits != 0 {
            let i = at + (hits.trailing_zeros() / 8) as usize;
            if h[i..i + n.len()] == *n {
                return true;
            }
            hits &= hits - 1;
        }
        at += 8;
    }
    (at..starts.len()).any(|i| h[i] == first && h[i..i + n.len()] == *n)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every piece of a text is found, and changed pieces only where `str::contains` finds
    /// them: phrases of every length at every place, so each path of the search is taken.
    #[test]
    fn finds_what_the_standard_search_finds() {
        let texts = [
            "",
            "a",
            "flying",
            "aaaaaaaaaaaaaaaaaaaaaaab",
            "whenever \u{2014} \u{2022} a creature you control dies, each opponent loses 1 life.",
            "destroy each nonland permanent with mana value x whose controller was dealt combat damage.\nflashback {5}{b}{g}",
        ];
        let mut asked = 0;
        for t in texts {
            for i in 0..=t.len() {
                for j in i..=t.len() {
                    let Some(p) = t.get(i..j) else { continue };
                    assert!(has_bytes(t.as_bytes(), p.as_bytes()), "{p:?} in {t:?}");
                    for q in [
                        format!("{p}s"),
                        format!("z{p}"),
                        p.replacen('e', "f", 1),
                        p.replacen('a', "b", 1),
                    ] {
                        for t in texts {
                            let want = t.contains(&q);
                            assert_eq!(
                                has_bytes(t.as_bytes(), q.as_bytes()),
                                want,
                                "{q:?} in {t:?}"
                            );
                            assert_eq!(Txt(t).contains(&q), want);
                            asked += 1;
                        }
                    }
                }
            }
        }
        assert!(asked > 100_000, "{asked}");
    }

    /// The same on bytes with the top bit set or next to the wanted one, where the
    /// eight-at-a-time test marks places that don't fit.
    #[test]
    fn near_misses_are_not_found() {
        let h: Vec<u8> = (0..4000u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8 & 0x83)
            .collect();
        for n in 1..5 {
            for w in 0..400u32 {
                let p: Vec<u8> = (0..n)
                    .map(|k| (w.wrapping_mul(40_503 + 7 * k) >> 5) as u8 & 0x83)
                    .collect();
                let want = h.windows(p.len()).any(|x| x == p);
                assert_eq!(has_bytes(&h, &p), want, "{p:?}");
            }
        }
    }
}
