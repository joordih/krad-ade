use krad_domain::{AgentPreset, ModelId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CustomRule {
    Plain,
    ProviderQualified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CustomProblem {
    Empty,
    Invalid,
    MissingProvider,
}

impl CustomRule {
    pub(crate) const fn for_harness(harness: AgentPreset) -> Option<Self> {
        match harness {
            AgentPreset::Opencode => Some(Self::ProviderQualified),
            AgentPreset::Gateway => None,
            _ if harness.model_delivery().is_some() => Some(Self::Plain),
            _ => None,
        }
    }

    pub(crate) const fn placeholder(self) -> &'static str {
        match self {
            Self::Plain => "model-id",
            Self::ProviderQualified => "provider/model",
        }
    }

    pub(crate) const fn hint(self) -> &'static str {
        match self {
            Self::Plain => "Sent to the harness as written.",
            Self::ProviderQualified => "Written as provider/model.",
        }
    }

    pub(crate) fn validate(self, text: &str) -> Result<ModelId, CustomProblem> {
        let text = text.trim();
        if text.is_empty() {
            return Err(CustomProblem::Empty);
        }
        let id = ModelId::parse(text).ok_or(CustomProblem::Invalid)?;
        match self {
            Self::Plain => Ok(id),
            Self::ProviderQualified if is_provider_qualified(id.as_str()) => Ok(id),
            Self::ProviderQualified => Err(CustomProblem::MissingProvider),
        }
    }
}

impl CustomProblem {
    pub(crate) const fn message(self) -> &'static str {
        match self {
            Self::Empty => "Type a model id.",
            Self::Invalid => "Use letters, digits and ._/:@-[] only.",
            Self::MissingProvider => "Add the provider first: provider/model.",
        }
    }
}

fn is_provider_qualified(id: &str) -> bool {
    id.split_once('/')
        .is_some_and(|(provider, model)| !provider.is_empty() && !model.is_empty())
}
