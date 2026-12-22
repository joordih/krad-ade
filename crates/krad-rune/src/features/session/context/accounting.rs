use super::{fraction, raw};
pub(super) const REST: usize = 3;
const REST_OF_CHAT: &str = "Reasoning and earlier messages";
const AGENT_SETUP: &str = "Agent instructions and tools";
pub(super) const NAMES: [&str; 3] = ["You", "Assistant", "Tool calls"];

pub(super) struct Group {
    pub(super) index: usize,
    pub(super) name: String,
    pub(super) count: u64,
    pub(super) share: f32,
}

fn setup(parts: &raw::Parts) -> impl Iterator<Item = &krad_domain::ContextSource> {
    parts
        .context
        .sources
        .iter()
        .filter(|source| source.origin == krad_domain::ContextOrigin::Harness)
}

pub(super) fn groups(parts: &raw::Parts, used: Option<u64>) -> Vec<Group> {
    let sum = parts.counts.iter().sum::<u64>();
    let known: u64 = setup(parts).map(|source| source.tokens).sum();
    let total = used.unwrap_or(sum.saturating_add(known)).max(known);
    let limit = total - known;
    let mut counts = parts.counts;
    if sum > limit {
        let mut remainders = [(0_u128, 0_usize); 3];
        let mut left = limit;
        for (index, n) in counts.iter_mut().enumerate() {
            let product = u128::from(*n) * u128::from(limit);
            *n = u64::try_from(product / u128::from(sum)).unwrap_or_default();
            left -= *n;
            remainders[index] = (product % u128::from(sum), index);
        }
        remainders.sort_by_key(|&(fraction, _)| std::cmp::Reverse(fraction));
        for (_, index) in remainders
            .into_iter()
            .take(usize::try_from(left).unwrap_or_default())
        {
            counts[index] += 1;
        }
    }
    let rest = if parts.context.sources.is_empty() {
        AGENT_SETUP
    } else {
        REST_OF_CHAT
    };
    let mut result: Vec<_> = counts
        .into_iter()
        .chain([limit.saturating_sub(sum)])
        .zip(NAMES.into_iter().chain([rest]).map(str::to_owned))
        .chain(setup(parts).map(|source| (source.tokens, source.name.clone())))
        .enumerate()
        .filter(|(_, (count, _))| *count > 0)
        .map(|(index, (count, name))| Group {
            index,
            name,
            count,
            share: share_of(count, total),
        })
        .collect();
    result.sort_by_key(|g| std::cmp::Reverse(g.count));
    result
}
pub(super) fn share_of(count: u64, limit: u64) -> f32 {
    let share = fraction(count, limit);
    if count > 0 && limit > 0 {
        share.max(f32::EPSILON)
    } else {
        share
    }
}

pub(super) fn note(parts: &raw::Parts, used: Option<u64>) -> String {
    let sum = parts.counts.iter().sum::<u64>();
    let known: u64 = setup(parts).map(|source| source.tokens).sum();
    let mut text = match used.map(|used| used.saturating_sub(known)) {
        None => "Estimated from the loaded messages. The provider did not report a total.".to_owned(),
        Some(limit) if sum > limit => format!(
            "The estimate was reduced by {} to match the provider's total.",
            percent(share_of(sum - limit, sum))
        ),
        Some(_) if known > 0 => {
            "Agent figures come from the provider. Messages are estimated from their text.".to_owned()
        }
        Some(limit) if sum < limit => "Messages are estimated from their text. The rest is what the agent adds: its instructions, tools and reasoning.".to_owned(),
        Some(_) => "Estimated from the loaded messages.".to_owned(),
    };
    if parts.first_message > 0 {
        use std::fmt::Write;
        let _ = write!(
            text,
            " Earlier messages not loaded: {} of {}.",
            parts.first_message, parts.total_messages
        );
    }
    text
}

pub(super) fn percent(share: f32) -> String {
    if share == 0. {
        "0%".into()
    } else if share >= 1. {
        "100%".into()
    } else if share >= 0.9995 {
        ">99.9%".into()
    } else if share < 0.001 {
        "<0.1%".into()
    } else if !(0.01..0.995).contains(&share) {
        format!("{:.1}%", share * 100.)
    } else {
        format!("{:.0}%", share * 100.)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn percentages_distinguish_partial_and_exact_limits() {
        assert_eq!(percent(0.), "0%");
        assert_eq!(percent(0.0001), "<0.1%");
        assert_eq!(percent(0.998), "99.8%");
        assert_eq!(percent(0.9999), ">99.9%");
        assert_eq!(percent(1.), "100%");
    }
    #[test]
    fn budget_separates_missing_tokens_and_scales_estimates_without_exceeding_the_window() {
        let mut parts = raw::Parts::default();
        parts.counts = [20, 40, 60];
        let partial = groups(&parts, Some(200));
        assert_eq!((partial[0].index, partial[0].count), (3, 80));
        let scaled = groups(&parts, Some(60));
        assert_eq!(
            scaled.iter().map(|g| g.count).collect::<Vec<_>>(),
            [30, 20, 10]
        );
        assert!(groups(&parts, Some(0)).is_empty());
        assert_eq!(groups(&parts, None).len(), 3);
    }

    #[test]
    fn scaling_accounts_for_every_token_even_when_all_shares_are_fractional() {
        let mut parts = raw::Parts::default();
        for counts in [[1, 1, 1], [0, 2, 5], [91, 35, 3], [7, 0, 9]] {
            parts.counts = counts;
            for limit in 0..=counts.iter().sum() {
                let rows = groups(&parts, Some(limit));
                assert_eq!(rows.iter().map(|g| g.count).sum::<u64>(), limit);
                assert!(rows.iter().all(|g| g.index < 3 && counts[g.index] > 0));
            }
        }
        parts.counts = [1, 2, 4];
        let rows = groups(&parts, Some(3));
        assert_eq!((rows[0].index, rows[0].count), (2, 2));
        assert_eq!((rows[1].index, rows[1].count), (1, 1));
    }

    #[test]
    fn the_sources_an_agent_reports_are_named_instead_of_left_over() {
        use krad_domain::{ContextOrigin, ContextSource};
        let source = |name: &str, tokens, origin| ContextSource {
            name: name.into(),
            tokens,
            origin,
        };
        let mut parts = raw::Parts::default();
        parts.counts = [10, 20, 0];
        parts.context.sources = vec![
            source("System prompt", 3_000, ContextOrigin::Harness),
            source("Messages", 100, ContextOrigin::Conversation),
        ];
        let rows = groups(&parts, Some(3_100));
        let named: Vec<_> = rows.iter().map(|g| (g.name.as_str(), g.count)).collect();
        assert_eq!(
            named,
            [
                ("System prompt", 3_000),
                (REST_OF_CHAT, 70),
                ("Assistant", 20),
                ("You", 10)
            ]
        );
        assert_eq!(groups(&parts, Some(500))[0].count, 3_000);
        parts.context.sources.clear();
        assert_eq!(groups(&parts, Some(3_100))[0].name, AGENT_SETUP);
    }

    #[test]
    fn incomplete_history_and_adjustment_are_visible() {
        let mut parts = raw::Parts::default();
        parts.counts = [60, 40, 0];
        parts.first_message = 3;
        parts.total_messages = 20;
        let message = note(&parts, Some(91));
        assert!(message.contains("9%"));
        assert!(message.contains("3 of 20"));
        assert!(note(&parts, None).contains("did not report"));
        assert_eq!(percent(share_of(1, 200_000)), "<0.1%");
        assert_eq!(percent(share_of(199_999, 200_000)), ">99.9%");
    }
}
