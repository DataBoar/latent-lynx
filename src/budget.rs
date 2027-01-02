//! Selection under a hard budget (ADR-0013): a pure function over costs.
//!
//! The only unit today is `utf8-bytes`. `tokens` needs a pinned profile, and the closed registry
//! is still empty: the first target tokenizer is chosen in latent-lynx#74. The embedder's own
//! tokenizer never counts for the budget.

/// Outcome of [`select`]: one flag per candidate, in the same order, and the budget used.
#[derive(Debug, PartialEq, Eq)]
pub struct Selection {
    pub selected: Vec<bool>,
    pub used: u64,
}

/// `rank-greedy-v1`: walk the candidates in rank order, take each one that still fits and skip
/// the ones that do not. A sum past `u64` counts as over the limit.
pub fn select(costs: &[u64], limit: u64) -> Selection {
    let mut used = 0u64;
    let selected = costs
        .iter()
        .map(|cost| match used.checked_add(*cost) {
            Some(total) if total <= limit => {
                used = total;
                true
            }
            _ => false,
        })
        .collect();
    Selection { selected, used }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_of_cases() {
        for (costs, limit, selected, used) in [
            (vec![], 10, vec![], 0),
            (vec![11, 20], 10, vec![false, false], 0),
            (vec![10], 10, vec![true], 10),
            (vec![20, 3, 8, 7], 10, vec![false, true, false, true], 10),
            (vec![1, 2], 100, vec![true, true], 3),
            (vec![u64::MAX, 1], u64::MAX, vec![true, false], u64::MAX),
            (vec![1, u64::MAX], u64::MAX, vec![true, false], 1),
        ] {
            let got = select(&costs, limit);
            assert_eq!(got, Selection { selected, used }, "{costs:?} limit {limit}");
        }
    }

    /// Every list of 4 costs in 0..=5 under every limit in 0..=12.
    #[test]
    fn used_is_the_sum_and_never_passes_the_limit() {
        for n in 0..6u64.pow(4) {
            let costs: Vec<u64> = (0..4).map(|i| n / 6u64.pow(i) % 6).collect();
            for limit in 0..=12 {
                let got = select(&costs, limit);
                let chosen = costs.iter().zip(&got.selected).filter(|(_, s)| **s);
                assert_eq!(chosen.map(|(c, _)| c).sum::<u64>(), got.used);
                assert!(got.used <= limit, "{costs:?} limit {limit}");
            }
        }
    }
}
