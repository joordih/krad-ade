mod scale;
pub(crate) mod slider;

use krad_domain::{snap_effort, AgentPreset, Effort, EffortSnap, ModelOffer};

pub(crate) fn offered(
    harness: AgentPreset,
    model: Option<&str>,
    offers: &[ModelOffer],
) -> Vec<Effort> {
    let fixed = harness.offered_efforts();
    if offers.iter().all(|offer| offer.efforts.is_empty()) {
        return fixed.to_vec();
    }
    let chosen = model.and_then(|id| offers.iter().find(|offer| offer.answers_to(id)));
    if let Some(offer) = chosen {
        return offer.efforts.clone();
    }
    if fixed.is_empty() {
        return shared(offers);
    }
    fixed.to_vec()
}

fn shared(offers: &[ModelOffer]) -> Vec<Effort> {
    Effort::LEVELS
        .into_iter()
        .filter(|level| offers.iter().all(|offer| offer.efforts.contains(level)))
        .collect()
}

pub(crate) fn fitted(effort: Option<Effort>, levels: &[Effort]) -> Option<Effort> {
    match snap_effort(effort, levels) {
        EffortSnap::Kept => effort,
        EffortSnap::Moved { to, .. } => Some(to),
        EffortSnap::Dropped(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(value: &str, efforts: &[Effort]) -> ModelOffer {
        ModelOffer {
            value: value.to_owned(),
            efforts: efforts.to_vec(),
            ..ModelOffer::default()
        }
    }

    #[test]
    fn a_chosen_model_offers_only_its_own_levels() {
        let offers = [
            offer("full", &Effort::ALL),
            offer("short", &[Effort::Low, Effort::High]),
            offer("plain", &[]),
        ];
        let levels = |model| offered(AgentPreset::ClaudeCode, Some(model), &offers);
        assert_eq!(levels("short"), [Effort::Low, Effort::High]);
        assert_eq!(levels("plain"), []);
        assert_eq!(levels("unlisted"), Effort::ALL);
    }

    #[test]
    fn a_catalog_without_levels_falls_back_to_the_harness() {
        let offers = [offer("saved", &[])];
        assert_eq!(
            offered(AgentPreset::ClaudeCode, Some("saved"), &offers),
            Effort::ALL
        );
        assert_eq!(offered(AgentPreset::Codex, Some("saved"), &offers), []);
    }

    #[test]
    fn without_a_model_only_the_levels_every_model_takes_are_offered() {
        let offers = [
            offer("one", &[Effort::Low, Effort::Medium, Effort::High]),
            offer("two", &[Effort::Medium, Effort::High, Effort::Ultra]),
        ];
        assert_eq!(
            offered(AgentPreset::Codex, None, &offers),
            [Effort::Medium, Effort::High]
        );
    }

    #[test]
    fn an_effort_moves_to_the_nearest_level_or_is_dropped() {
        assert_eq!(
            fitted(Some(Effort::Max), &[Effort::Low, Effort::High]),
            Some(Effort::High)
        );
        assert_eq!(fitted(Some(Effort::Max), &[]), None);
        assert_eq!(fitted(None, &Effort::ALL), None);
    }
}
