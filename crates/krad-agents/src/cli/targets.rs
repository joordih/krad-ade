use krad_domain::{Resolution, TargetCandidate, TargetKind};

use super::exit::Exit;
use super::request::parse_options;
use super::verb::Verb;
use crate::client::call;
use crate::discovery::ApiFile;
use crate::env::bus_env;
use crate::handle::Caller;
use crate::protocol::{Request, Response};

const NOT_FOUND: &str = "No target matches";
const AMBIGUOUS: &str = "is ambiguous; use one of these ids:";
const CANDIDATE_INDENT: &str = "  ";
const COLUMN_GAP: &str = "  ";

pub(super) enum Targeted {
    Args(Vec<String>),
    Refused { exit: Exit, message: String },
}

const fn target_kind(verb: Verb) -> Option<TargetKind> {
    match verb {
        Verb::Wait | Verb::Read | Verb::Send | Verb::Close => Some(TargetKind::Terminal),
        Verb::Changes | Verb::Diff => Some(TargetKind::Session),
        _ => None,
    }
}

fn candidate_line(candidate: &TargetCandidate) -> String {
    format!(
        "{CANDIDATE_INDENT}{}{COLUMN_GAP}{}",
        candidate.id, candidate.label
    )
}

pub(super) fn resolve_named_target(
    verb: Verb,
    args: &[String],
    api_file: Option<&ApiFile>,
) -> Targeted {
    let unchanged = || Targeted::Args(args.to_vec());
    let Some(kind) = target_kind(verb) else {
        return unchanged();
    };
    let Ok(options) = parse_options(args) else {
        return unchanged();
    };
    let Some(named) = options.positional.first().cloned() else {
        return unchanged();
    };
    if named.parse::<u64>().is_ok() {
        return unchanged();
    }
    let Some(bus) = bus_env(api_file) else {
        return unchanged();
    };
    let Ok(from) = bus.terminal.parse::<Caller>() else {
        return unchanged();
    };
    let request = Request::Resolve {
        kinds: vec![kind],
        queries: vec![named.clone()],
    };
    let Ok(Response::Resolved(resolved)) = call(&bus.endpoint, &bus.token, &from, request) else {
        return unchanged();
    };
    let Some(resolution) = resolved.into_iter().next().map(|found| found.resolution) else {
        return unchanged();
    };
    match resolution {
        Resolution::Resolved { target } => {
            let id = target.id.to_string();
            let mut swapped = false;
            Targeted::Args(
                args.iter()
                    .map(|arg| {
                        if !swapped && *arg == named {
                            swapped = true;
                            id.clone()
                        } else {
                            arg.clone()
                        }
                    })
                    .collect(),
            )
        }
        Resolution::Ambiguous { candidates } => Targeted::Refused {
            exit: Exit::Ambiguous,
            message: std::iter::once(format!("\"{named}\" {AMBIGUOUS}"))
                .chain(candidates.iter().map(candidate_line))
                .collect::<Vec<_>>()
                .join("\n"),
        },
        Resolution::NotFound | Resolution::Unknown => Targeted::Refused {
            exit: Exit::NotFound,
            message: format!("{NOT_FOUND} \"{named}\""),
        },
    }
}
