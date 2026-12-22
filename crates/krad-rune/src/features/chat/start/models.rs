#[cfg(test)]
use crate::runtime::model_id::CustomProblem;
use crate::runtime::model_id::CustomRule;
use krad_domain::{AgentPreset, ContextSize, ModelId, ModelOffer, ModelSource};

const DEFAULT_NAME: &str = "Choose model";
const PROVIDER_SEPARATOR: char = '/';
const ONE_MILLION: &str = "1M";
const FREE_SOURCE: &str = "free";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ModelOption {
    pub(super) id: String,
    aliases: Vec<String>,
    pub(super) provider: String,
    pub(super) name: String,
    pub(super) context: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Row<'a> {
    Default,
    GatewaySettings,
    Offer(&'a ModelOption),
    Custom,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Active {
    pub(super) row: usize,
    pub(super) provider: String,
    pub(super) name: String,
}

pub(super) fn default_provider(harness: AgentPreset) -> &'static str {
    match harness.adapted_harness() {
        AgentPreset::ClaudeCode => "anthropic",
        AgentPreset::Codex => "openai",
        AgentPreset::Opencode => "opencode",
        AgentPreset::Gateway => "gateway",
        AgentPreset::Antigravity => "Antigravity",
        AgentPreset::CommandCode => "Command Code",
        AgentPreset::Acp(id) if id.as_str() == "gemini-cli" => "Gemini",
        AgentPreset::Shell | AgentPreset::Acp(_) => "agent",
    }
}

pub(super) fn model_options(harness: AgentPreset, offers: &[ModelOffer]) -> Vec<ModelOption> {
    offers
        .iter()
        .filter(|offer| ModelId::parse(&offer.value).is_some())
        .map(|offer| ModelOption {
            id: offer.value.clone(),
            aliases: offer.aliases.clone(),
            provider: offer_provider(harness, offer),
            name: offer_name(offer),
            context: match offer.context {
                Some(ContextSize::OneMillion) => ONE_MILLION,
                None => "",
            },
        })
        .collect()
}

fn offer_name(offer: &ModelOffer) -> String {
    if offer.name.trim().is_empty() {
        krad_domain::model_label(&offer.value)
    } else {
        offer.name.clone()
    }
}

fn offer_provider(harness: AgentPreset, offer: &ModelOffer) -> String {
    offer
        .value
        .split_once(PROVIDER_SEPARATOR)
        .map(|(prefix, _)| prefix.to_owned())
        .or_else(|| match &offer.source {
            Some(ModelSource::Provider(name) | ModelSource::Plan { name, .. }) => {
                Some(name.clone())
            }
            Some(ModelSource::Free) => Some(FREE_SOURCE.to_owned()),
            None => None,
        })
        .unwrap_or_else(|| default_provider(harness).to_owned())
}

pub(super) fn rows(harness: AgentPreset, options: &[ModelOption]) -> Vec<Row<'_>> {
    std::iter::once(Row::Default)
        .chain(options.iter().map(Row::Offer))
        .chain((harness == AgentPreset::Gateway).then_some(Row::GatewaySettings))
        .chain(CustomRule::for_harness(harness).map(|_| Row::Custom))
        .collect()
}

pub(super) fn offered<'a>(choice: &ModelId, options: &'a [ModelOption]) -> Option<&'a ModelOption> {
    options
        .iter()
        .find(|option| option.id == choice.as_str())
        .or_else(|| {
            options
                .iter()
                .find(|option| option.aliases.iter().any(|alias| alias == choice.as_str()))
        })
}

pub(super) fn active(
    harness: AgentPreset,
    choice: Option<&ModelId>,
    offers: &[ModelOffer],
) -> Active {
    let Some(choice) = choice else {
        return Active {
            row: 0,
            provider: default_provider(harness).to_owned(),
            name: DEFAULT_NAME.to_owned(),
        };
    };
    let mut count = 0;
    let mut alias = None;
    for offer in offers {
        if ModelId::parse(&offer.value).is_none() {
            continue;
        }
        count += 1;
        if offer.value == choice.as_str() {
            return Active {
                row: count,
                provider: offer_provider(harness, offer),
                name: offer_name(offer),
            };
        }
        if alias.is_none() && offer.answers_to(choice.as_str()) {
            alias = Some((count, offer));
        }
    }
    if let Some((row, offer)) = alias {
        return Active {
            row,
            provider: offer_provider(harness, offer),
            name: offer_name(offer),
        };
    }
    Active {
        row: if CustomRule::for_harness(harness).is_some() {
            count + 1
        } else {
            0
        },
        provider: choice
            .as_str()
            .split_once(PROVIDER_SEPARATOR)
            .map_or_else(|| default_provider(harness), |(provider, _)| provider)
            .to_owned(),
        name: krad_domain::model_label(choice.as_str()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_ids_follow_each_harness_rule() {
        assert_eq!(CustomRule::for_harness(AgentPreset::Gateway), None);
        assert_eq!(
            CustomRule::for_harness(AgentPreset::ClaudeCode),
            Some(CustomRule::Plain)
        );
        assert_eq!(CustomRule::Plain.validate("  "), Err(CustomProblem::Empty));
        assert_eq!(
            CustomRule::Plain.validate("has space"),
            Err(CustomProblem::Invalid)
        );
        assert_eq!(
            CustomRule::ProviderQualified.validate("model"),
            Err(CustomProblem::MissingProvider)
        );
        assert_eq!(
            CustomRule::ProviderQualified.validate("/model"),
            Err(CustomProblem::MissingProvider)
        );
        assert_eq!(
            CustomRule::ProviderQualified
                .validate(" provider/model ")
                .map(String::from),
            Ok("provider/model".to_owned())
        );
    }

    #[test]
    fn offers_that_are_not_model_ids_are_left_out() {
        let offers = [ModelOffer {
            value: "not a model".to_owned(),
            ..ModelOffer::default()
        }];
        assert_eq!(model_options(AgentPreset::Codex, &offers), []);
    }
}
