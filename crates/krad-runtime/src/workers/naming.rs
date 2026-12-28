use krad_domain::{AgentPreset, ModelId, ModelOffer};

const UNKNOWN_MODEL: &str = "is not a model of that agent";
const SEVERAL_MODELS: &str = "names several models of that agent";
const OFFERED: &str = "It offers";
const UNKNOWN_ANYWHERE: &str = "is not a model any agent offers here";
const HARNESS_SEPARATOR: &str = "; ";
const LISTED: usize = 24;
const MAKERS: [(&str, AgentPreset); 7] = [
    ("gpt", AgentPreset::Codex),
    ("codex", AgentPreset::Codex),
    ("claude", AgentPreset::ClaudeCode),
    ("opus", AgentPreset::ClaudeCode),
    ("sonnet", AgentPreset::ClaudeCode),
    ("haiku", AgentPreset::ClaudeCode),
    ("fable", AgentPreset::ClaudeCode),
];

fn plain(name: &str) -> String {
    name.chars()
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn values<'a>(offers: impl IntoIterator<Item = &'a ModelOffer>) -> String {
    offers
        .into_iter()
        .take(LISTED)
        .map(|offer| offer.value.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn only(
    offers: &[ModelOffer],
    fits: impl Fn(&str) -> bool,
) -> Result<Option<&ModelOffer>, Vec<&ModelOffer>> {
    let found: Vec<_> = offers
        .iter()
        .filter(|offer| {
            [&offer.value, &offer.name]
                .into_iter()
                .chain(&offer.aliases)
                .any(|name| fits(&plain(name)))
        })
        .collect();
    match found.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(one)),
        _ => Err(found),
    }
}

fn offered<'a>(
    wanted: &ModelId,
    offers: &'a [ModelOffer],
) -> Result<Option<&'a ModelOffer>, Vec<&'a ModelOffer>> {
    let asked = wanted.as_str();
    if let Some(exact) = offers.iter().find(|offer| offer.answers_to(asked)) {
        return Ok(Some(exact));
    }
    let key = plain(asked);
    match only(offers, |name| name == key) {
        Ok(None) if !key.is_empty() => only(offers, |name| name.contains(&key)),
        found => found,
    }
}

fn several_models(wanted: &ModelId, several: Vec<&ModelOffer>) -> String {
    format!("{wanted} {SEVERAL_MODELS}: {}", values(several))
}

pub(crate) fn named_model(wanted: &ModelId, offers: &[ModelOffer]) -> Result<ModelId, String> {
    if offers.is_empty() || offers.iter().any(|offer| offer.answers_to(wanted.as_str())) {
        return Ok(wanted.clone());
    }
    match offered(wanted, offers) {
        Ok(Some(offer)) => {
            ModelId::parse(&offer.value).ok_or_else(|| format!("{wanted} {UNKNOWN_MODEL}"))
        }
        Ok(None) => Err(format!(
            "{wanted} {UNKNOWN_MODEL}. {OFFERED}: {}",
            values(offers)
        )),
        Err(several) => Err(several_models(wanted, several)),
    }
}

fn maker_of(name: &str) -> Option<AgentPreset> {
    MAKERS
        .iter()
        .find(|(family, _)| name.starts_with(family))
        .map(|(_, harness)| *harness)
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WantedModel<'a> {
    pub(crate) model: &'a ModelId,
    pub(crate) harness: Option<AgentPreset>,
}

pub(crate) fn harnesses_to_list(
    wanted: WantedModel<'_>,
    listings: &[(AgentPreset, &[ModelOffer])],
    gateway: &[ModelOffer],
) -> Vec<AgentPreset> {
    let offers_it = |offers: &[ModelOffer]| !matches!(offered(wanted.model, offers), Ok(None));
    let unlisted = |wanted: Option<AgentPreset>| {
        listings
            .iter()
            .filter(|(harness, offers)| {
                offers.is_empty() && wanted.is_none_or(|wanted| wanted == *harness)
            })
            .map(|(harness, _)| *harness)
            .collect()
    };
    if wanted.harness.is_some() {
        return unlisted(wanted.harness);
    }
    if let Some(maker) = maker_of(&plain(wanted.model.as_str())) {
        return unlisted(Some(maker));
    }
    if listings.iter().any(|(_, offers)| offers_it(offers)) || offers_it(gateway) {
        return Vec::new();
    }
    unlisted(None)
}

pub(crate) fn harness_offering(
    wanted: &ModelId,
    listings: &[(AgentPreset, &[ModelOffer])],
    gateway: &[ModelOffer],
) -> Result<AgentPreset, String> {
    let listed = || listings.iter().filter(|(_, offers)| !offers.is_empty());
    for (harness, offers) in listed() {
        match offered(wanted, offers) {
            Ok(Some(_)) => return Ok(*harness),
            Ok(None) => {}
            Err(several) => return Err(several_models(wanted, several)),
        }
    }
    let on_gateway = offered(wanted, gateway);
    if matches!(on_gateway, Ok(Some(_))) {
        return Ok(AgentPreset::Gateway);
    }
    let maker = maker_of(&plain(wanted.as_str()));
    if let Some((harness, _)) = listings
        .iter()
        .find(|(harness, offers)| maker == Some(*harness) && offers.is_empty())
    {
        return Ok(*harness);
    }
    if let Err(several) = on_gateway {
        return Err(several_models(wanted, several));
    }
    let last = (AgentPreset::Gateway, gateway);
    let known: Vec<String> = listed()
        .chain((!gateway.is_empty()).then_some(&last))
        .map(|(harness, offers)| {
            format!(
                "{}: {}",
                harness.adapted_harness().display_name(),
                values(*offers)
            )
        })
        .collect();
    Err(format!(
        "{wanted} {UNKNOWN_ANYWHERE}. {}",
        known.join(HARNESS_SEPARATOR)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(value: &str, name: &str) -> ModelOffer {
        ModelOffer {
            value: value.to_owned(),
            name: name.to_owned(),
            ..ModelOffer::default()
        }
    }

    fn named(wanted: &str, offers: &[ModelOffer]) -> Result<String, String> {
        let wanted = ModelId::parse(wanted).ok_or("not a model id")?;
        named_model(&wanted, offers).map(|model| model.as_str().to_owned())
    }

    fn codex() -> [ModelOffer; 3] {
        [
            offer("gpt-6-luna", "GPT-6 Luna"),
            offer("gpt-6-luna-mini", "GPT-6 Luna mini"),
            offer("gpt-6.3-astra", "GPT-6.3 Astra"),
        ]
    }

    #[test]
    fn a_spoken_model_name_finds_the_offered_one() {
        for wanted in ["gpt-6-luna", "gpt6luna", "GPT-6-Luna"] {
            assert_eq!(named(wanted, &codex()).as_deref(), Ok("gpt-6-luna"));
        }
        assert_eq!(named("astra", &codex()).as_deref(), Ok("gpt-6.3-astra"));
        let claude = [offer("opus", "Claude Opus 5.6")];
        assert_eq!(named("Opus-5.6", &claude).as_deref(), Ok("opus"));
    }

    #[test]
    fn an_unknown_or_ambiguous_model_is_refused_with_the_choices() {
        let unknown = named("sonnet", &codex()).err().unwrap_or_default();
        assert!(unknown.contains("gpt-6-luna, gpt-6-luna-mini, gpt-6.3-astra"));
        let several = named("luna", &codex()).err().unwrap_or_default();
        assert!(several.contains("gpt-6-luna-mini") && !several.contains("astra"));
    }

    #[test]
    fn without_a_model_list_the_name_is_kept() {
        assert_eq!(named("Custom/Model", &[]).as_deref(), Ok("Custom/Model"));
    }

    #[test]
    fn a_model_without_a_harness_goes_to_the_one_that_offers_it() {
        let claude = [offer("opus", "Opus 5.6"), offer("sonnet", "Sonnet 5.6")];
        let codex = codex();
        let opencode = [offer("openai/gpt-6-luna", "GPT-6 Luna")];
        let found = |wanted: &str, codex: &[ModelOffer]| {
            let wanted = ModelId::spoken(wanted).ok_or("not a model id")?;
            harness_offering(
                &wanted,
                &[
                    (AgentPreset::ClaudeCode, &claude),
                    (AgentPreset::Codex, codex),
                    (AgentPreset::Opencode, &opencode),
                ],
                &[
                    offer("openai/gpt-6.3-astra", "GPT-6.3 Astra"),
                    offer("google/gemini-3-pro", "Gemini 3 Pro"),
                ],
            )
        };
        assert_eq!(found("gpt 6 luna", &codex), Ok(AgentPreset::Codex));
        assert_eq!(found("opus", &codex), Ok(AgentPreset::ClaudeCode));
        assert_eq!(found("gpt 6.3 astra", &codex), Ok(AgentPreset::Codex));
        assert_eq!(found("gpt 6.3 astra", &[]), Ok(AgentPreset::Gateway));
        assert_eq!(found("gpt 7", &[]), Ok(AgentPreset::Codex));
        assert_eq!(found("gemini 3 pro", &codex), Ok(AgentPreset::Gateway));
        let unknown = found("mistral", &codex).err().unwrap_or_default();
        assert!(["gpt-6-luna-mini", "sonnet", "google/gemini-3-pro"]
            .iter()
            .all(|model| unknown.contains(model)));
        assert!(found("luna", &codex).is_err());
    }

    #[test]
    fn only_the_lists_that_can_settle_a_model_are_awaited() {
        let codex = codex();
        let gateway = [offer("google/gemini-3-pro", "Gemini 3 Pro")];
        let awaited = |model: &str, harness, codex: &[ModelOffer]| {
            let model = ModelId::spoken(model).ok_or("not a model id")?;
            let listings: [(_, &[ModelOffer]); 3] = [
                (AgentPreset::Codex, codex),
                (AgentPreset::ClaudeCode, &[]),
                (AgentPreset::Antigravity, &[]),
            ];
            let wanted = WantedModel {
                model: &model,
                harness,
            };
            Ok::<_, &str>(harnesses_to_list(wanted, &listings, &gateway))
        };
        let claude = AgentPreset::ClaudeCode;
        assert_eq!(awaited("Opus 5.6", None, &codex), Ok(vec![claude]));
        assert_eq!(awaited("best", Some(claude), &codex), Ok(vec![claude]));
        assert_eq!(awaited("astra", None, &codex), Ok(Vec::new()));
        assert_eq!(awaited("gemini 3 pro", None, &codex), Ok(Vec::new()));
        assert_eq!(
            awaited("Gemini Neon", None, &codex),
            Ok(vec![claude, AgentPreset::Antigravity])
        );
        let resold = [offer("claude-opus-5-5", "Claude Opus 5.5")];
        assert_eq!(awaited("Opus 5.5", None, &resold), Ok(vec![claude]));
        assert_eq!(
            awaited("gpt 6 luna", None, &[]),
            Ok(vec![AgentPreset::Codex])
        );
    }
}
