use krad_domain::Effort;
use krad_host::local_output_within;
use std::path::Path;
use std::time::Duration;
use thiserror::Error;

use crate::live::control::ModelOffer;
use crate::transport::process::{harness_command, Runner};

const MODELS_ARGS: [&str; 1] = ["models"];
const LIST_TIMEOUT: Duration = Duration::from_secs(30);
const COLUMN_SEPARATOR: char = '\t';
const NAME_DETAIL_OPEN: &str = " (";
const MIN_GROUPED_VARIANTS: usize = 2;
const EFFORT_SUFFIXES: [(&str, Effort); 5] = [
    ("-xhigh", Effort::ExtraHigh),
    ("-high", Effort::High),
    ("-medium", Effort::Medium),
    ("-low", Effort::Low),
    ("-max", Effort::Max),
];

#[derive(Debug, Error)]
pub enum AntigravityError {
    #[error("cannot run agy: {0}")]
    Io(#[from] std::io::Error),
    #[error("agy did not answer: {0}")]
    Host(#[from] krad_host::HostError),
    #[error("agy could not list its models: {0}")]
    Listing(String),
}

struct Listed<'a> {
    value: &'a str,
    name: &'a str,
}

fn listed(line: &str) -> Option<Listed<'_>> {
    let (value, name) = line.split_once(COLUMN_SEPARATOR)?;
    let value = value.trim();
    let name = name.trim();
    if value.is_empty() {
        return None;
    }
    Some(Listed {
        value,
        name: if name.is_empty() { value } else { name },
    })
}

fn effort_variant(value: &str) -> Option<(&str, Effort)> {
    EFFORT_SUFFIXES.iter().find_map(|(suffix, effort)| {
        value
            .strip_suffix(suffix)
            .filter(|base| !base.is_empty())
            .map(|base| (base, *effort))
    })
}

fn base_name(name: &str) -> &str {
    name.rsplit_once(NAME_DETAIL_OPEN)
        .map_or(name, |(base, _)| base)
}

fn plain(entry: &Listed<'_>) -> ModelOffer {
    ModelOffer {
        value: entry.value.to_owned(),
        name: entry.name.to_owned(),
        ..ModelOffer::default()
    }
}

pub(crate) fn listed_models(text: &str) -> Vec<ModelOffer> {
    let entries: Vec<Listed<'_>> = text.lines().filter_map(listed).collect();
    let variants_of = |base: &str| {
        entries
            .iter()
            .filter(|entry| effort_variant(entry.value).is_some_and(|(of, _)| of == base))
            .count()
    };
    let mut offers: Vec<ModelOffer> = Vec::new();
    for entry in &entries {
        let Some((base, effort)) = effort_variant(entry.value)
            .filter(|(base, _)| variants_of(base) >= MIN_GROUPED_VARIANTS)
        else {
            offers.push(plain(entry));
            continue;
        };
        if let Some(group) = offers.iter_mut().find(|offer| offer.value == base) {
            group.efforts.push(effort);
            group.aliases.push(entry.value.to_owned());
            continue;
        }
        offers.push(ModelOffer {
            value: base.to_owned(),
            name: base_name(entry.name).to_owned(),
            efforts: vec![effort],
            default_effort: Some(effort),
            aliases: vec![entry.value.to_owned()],
            ..ModelOffer::default()
        });
    }
    for offer in &mut offers {
        offer.efforts.sort_unstable_by_key(|effort| effort.rank());
    }
    offers
}

/// # Errors
///
/// Fails when agy cannot be started or does not list its models.
#[tracing::instrument(skip_all)]
pub fn antigravity_models(
    runner: &Runner,
    cwd: &Path,
) -> Result<Vec<ModelOffer>, AntigravityError> {
    let args: Vec<String> = MODELS_ARGS.iter().map(|&arg| arg.to_owned()).collect();
    let command = harness_command(runner, cwd, &args, &[])?;
    let output = local_output_within(command, LIST_TIMEOUT)?;
    if !output.status.success() {
        return Err(AntigravityError::Listing(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(listed_models(&String::from_utf8_lossy(&output.stdout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTED: &str = "Fetching available models...\n\
                          gemini-4-hydrogen-high\tGemini 4 Hydrogen (High)\n\
                          gemini-4-hydrogen-xhigh\tGemini 4 Hydrogen (XHigh)\n\
                          gemini-4-hydrogen-low\tGemini 4 Hydrogen (Low)\n\
                          claude-opus-4-6-thinking\tClaude Opus 4.6 (Thinking)\n\
                          gpt-oss-120b-medium\tGPT-OSS 120B (Medium)\n\
                          bare-slug\t\n";

    #[test]
    fn effort_variants_fold_into_one_model_and_the_rest_keep_their_slug() {
        let offered = listed_models(LISTED);
        let shown: Vec<(&str, &str)> = offered
            .iter()
            .map(|offer| (offer.value.as_str(), offer.name.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("gemini-4-hydrogen", "Gemini 4 Hydrogen"),
                ("claude-opus-4-6-thinking", "Claude Opus 4.6 (Thinking)"),
                ("gpt-oss-120b-medium", "GPT-OSS 120B (Medium)"),
                ("bare-slug", "bare-slug"),
            ]
        );
        let hydrogen = &offered[0];
        assert_eq!(
            hydrogen.efforts,
            [Effort::Low, Effort::High, Effort::ExtraHigh]
        );
        assert_eq!(hydrogen.default_effort, Some(Effort::High));
        assert!(hydrogen.answers_to("gemini-4-hydrogen-xhigh"));
        assert_eq!(offered[1].efforts, []);
    }
}
