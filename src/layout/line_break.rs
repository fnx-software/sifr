//! Adaptive prefix search for word-wrapped lines.
//!
//! The selected prefix and its immediate successor are measured with the
//! actual contextual shaper. We do not estimate text widths from characters.
//! Typical spaced text has monotonic prefix widths; contextual shaping is not
//! mathematically guaranteed to be monotonic for every possible font/string.
//! Consequently a non-monotonic case can choose a different break than
//! exhaustive greedy scanning, but a returned prefix always fits.

pub(super) const INITIAL_HINT: usize = 12;

/// Find a fitting non-empty prefix. Every successful lower bound was measured
/// directly, and the upper bound (when present) was measured as overflowing.
pub(super) fn fit_prefix(
    remaining: usize,
    hint: usize,
    mut fits: impl FnMut(usize) -> bool,
) -> Option<usize> {
    if remaining == 0 {
        return None;
    }

    let probe = hint.clamp(1, remaining);
    let (mut low, mut high) = if fits(probe) {
        if probe == remaining {
            return Some(probe);
        }

        // Most successive lines fit approximately the same number of words.
        // Test the adjacent prefix before expanding the bracket.
        let mut low = probe;
        let mut step = 1usize;
        loop {
            let next = low.saturating_add(step).min(remaining);
            if !fits(next) {
                break (low, next);
            }
            low = next;
            if low == remaining {
                return Some(low);
            }
            step = step.saturating_mul(2);
        }
    } else {
        if probe == 1 {
            return None;
        }
        // The previous line's hint may be slightly too large.
        if fits(probe - 1) {
            return Some(probe - 1);
        }
        (0, probe - 1)
    };

    while high - low > 1 {
        let mid = low + (high - low) / 2;
        if fits(mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    (low > 0).then_some(low)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_exhaustive_search_for_monotonic_widths() {
        for remaining in 0..65 {
            for limit in 0..=remaining {
                for hint in [0, 1, 3, 12, 32, 100] {
                    let actual = fit_prefix(remaining, hint, |n| n <= limit);
                    assert_eq!(actual, (limit > 0).then_some(limit));
                }
            }
        }
    }

    #[test]
    fn nearby_hint_reduces_measurement_calls() {
        let mut calls = 0;
        let found = fit_prefix(200, 12, |n| {
            calls += 1;
            n <= 12
        });
        assert_eq!(found, Some(12));
        assert_eq!(calls, 2);
    }

    #[test]
    fn even_non_monotonic_measurements_return_a_verified_fit() {
        let widths = [3, 7, 6, 11, 8, 20];
        for limit in 0..21 {
            for hint in 1..=widths.len() {
                if let Some(n) = fit_prefix(widths.len(), hint, |n| widths[n - 1] <= limit) {
                    assert!(widths[n - 1] <= limit);
                    if n < widths.len() {
                        assert!(widths[n] > limit);
                    }
                }
            }
        }
    }
}
