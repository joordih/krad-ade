use super::ServerPlan;
use super::{
    adapter::{self, Roots},
    document::{self, Held, Stamp, Step},
    server::{Event, Pending},
    LanguageServers, Life, Slot,
};
use crate::features::editor::Problem;
use futures::FutureExt;
use krad_lsp::lsp_types::{
    request::{CodeActionRequest, CodeActionResolveRequest},
    CodeAction, CodeActionContext, CodeActionKind, CodeActionOrCommand, CodeActionParams,
    CodeActionTriggerKind, Diagnostic, PartialResultParams, TextDocumentIdentifier, TextEdit,
    WorkDoneProgressParams,
};
use krad_lsp::{file_uri, workspace_changes, LspClient};
use std::{
    collections::HashMap,
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

#[cfg(test)]
#[path = "../../../../tests/flows/editor_lsp_fixes/suite.rs"]
mod tests;
mod text;

const MAX_OFFERS: usize = 8;
const QUICK_FIX_FAMILY: &str = "quickfix.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FixAsk(u64);

impl FixAsk {
    const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) title: String,
    edits: Vec<TextEdit>,
}

pub(super) type Found = Result<Vec<Offer>, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FixRefused {
    Unavailable,
    CatchingUp,
    Stale,
    Invalid,
    ReadOnly,
    Opening,
}

impl fmt::Display for FixRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "No language server can fix this problem right now",
            Self::CatchingUp => "The language server is catching up with your edits. Try again.",
            Self::Stale => "The file changed since these fixes were found. Ask again.",
            Self::Invalid => "The fix does not fit the text of this file",
            Self::ReadOnly => "This file is read only right now",
            Self::Opening => "The file is still opening. Try again.",
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FixState {
    Asking,
    Offered(Vec<Offer>),
    Opening(QuickFix),
    Applied(String),
    Failed(String),
    Refused(FixRefused),
}

struct Asked {
    ask: FixAsk,
    plan: ServerPlan,
    root: PathBuf,
    relative: PathBuf,
    base: Stamp,
}

pub(crate) struct Fixing {
    asked: Option<Asked>,
    pub(crate) problem: Problem,
    pub(crate) state: FixState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct QuickFix {
    pub(crate) title: String,
    pub(crate) root: PathBuf,
    pub(crate) relative: PathBuf,
    pub(crate) line: Option<usize>,
    pub(crate) base: Stamp,
    pub(crate) edits: Vec<TextEdit>,
}

impl QuickFix {
    pub(crate) fn apply(&self, text: &str) -> Result<String, FixRefused> {
        if Stamp::from(text) != self.base {
            return Err(FixRefused::Stale);
        }
        text::apply(text, &self.edits).ok_or(FixRefused::Invalid)
    }
}

#[derive(Default)]
pub(super) struct Diagnosed {
    files: HashMap<ServerPlan, HashMap<PathBuf, Vec<Diagnostic>>>,
}

impl Diagnosed {
    pub(super) fn set(
        &mut self,
        plan: ServerPlan,
        path: PathBuf,
        mut diagnostics: Vec<Diagnostic>,
    ) {
        let files = self.files.entry(plan).or_default();
        if diagnostics.is_empty() {
            files.remove(&path);
        } else {
            diagnostics.sort_by_key(|item| item.range.start.line);
            files.insert(path, diagnostics);
        }
    }

    pub(super) fn forget_source(&mut self, plan: &ServerPlan) {
        self.files.remove(plan);
    }

    pub(super) fn forget_path(&mut self, path: &Path) {
        for files in self.files.values_mut() {
            files.remove(path);
        }
    }

    pub(super) fn clear(&mut self) {
        self.files.clear();
    }

    fn find(&self, problem: &Problem) -> Option<(&ServerPlan, &Diagnostic)> {
        let path = problem.path.as_deref()?;
        self.files.iter().find_map(|(plan, files)| {
            let line = u32::try_from(problem.line?.checked_sub(1)?).ok()?;
            let diagnostics = files.get(path)?;
            let first = diagnostics.partition_point(|item| item.range.start.line < line);
            diagnostics[first..]
                .iter()
                .take_while(|item| item.range.start.line == line)
                .find(|diagnostic| adapter::problem(path, diagnostic) == *problem)
                .map(|diagnostic| (plan, diagnostic))
        })
    }
}

fn quick(action: &CodeAction) -> bool {
    action.disabled.is_none()
        && action.kind.as_ref().is_none_or(|kind| {
            *kind == CodeActionKind::QUICKFIX || kind.as_str().starts_with(QUICK_FIX_FAMILY)
        })
}

fn offer(action: CodeAction, roots: &Roots, relative: &Path) -> Option<Offer> {
    if !quick(&action) || action.command.is_some() {
        return None;
    }
    let changes = workspace_changes(action.edit?);
    let only_text =
        changes.created.is_empty() && changes.renamed.is_empty() && changes.deleted.is_empty();
    let [(path, edits)] = <[(PathBuf, Vec<TextEdit>); 1]>::try_from(changes.edited).ok()?;
    let this_file = roots.within(&path).as_deref() == Some(relative);
    (only_text && this_file && !edits.is_empty()).then_some(Offer {
        title: action.title,
        edits,
    })
}

async fn find(
    client: LspClient,
    params: CodeActionParams,
    roots: Arc<Roots>,
    relative: PathBuf,
) -> Found {
    let answer = client
        .request::<CodeActionRequest>(&params)
        .await
        .map_err(|error| error.to_string())?;
    let mut offers = Vec::new();
    for item in answer.unwrap_or_default() {
        if offers.len() == MAX_OFFERS {
            break;
        }
        let CodeActionOrCommand::CodeAction(action) = item else {
            continue;
        };
        if !quick(&action) {
            continue;
        }
        let action = if action.edit.is_none() && action.data.is_some() {
            match client.request::<CodeActionResolveRequest>(&action).await {
                Ok(resolved) => resolved,
                Err(_) => continue,
            }
        } else {
            action
        };
        offers.extend(offer(action, &roots, &relative));
    }
    Ok(offers)
}

fn params(uri: krad_lsp::lsp_types::Uri, diagnostic: Diagnostic) -> CodeActionParams {
    CodeActionParams {
        text_document: TextDocumentIdentifier::new(uri),
        range: diagnostic.range,
        context: CodeActionContext {
            diagnostics: vec![diagnostic],
            only: Some(vec![CodeActionKind::QUICKFIX]),
            trigger_kind: Some(CodeActionTriggerKind::INVOKED),
        },
        work_done_progress_params: WorkDoneProgressParams::default(),
        partial_result_params: PartialResultParams::default(),
    }
}

impl LanguageServers {
    pub(in crate::features::editor) fn fixing(&self) -> Option<&Fixing> {
        self.fixing.as_ref()
    }

    pub(in crate::features::editor) fn fixable(&self, problem: &Problem) -> bool {
        self.diagnosed.find(problem).is_some()
    }

    pub(in crate::features::editor) fn dismiss_fix(&mut self) {
        self.fixing = None;
    }

    pub(in crate::features::editor) fn ask_fix(
        &mut self,
        root: &Path,
        problem: &Problem,
        now: Instant,
    ) {
        self.last_ask = self.last_ask.next();
        let (asked, state) = match self.request_fixes(root, problem, self.last_ask, now) {
            Ok(asked) => (Some(asked), FixState::Asking),
            Err(refused) => (None, FixState::Refused(refused)),
        };
        self.fixing = Some(Fixing {
            asked,
            problem: problem.clone(),
            state,
        });
    }

    fn request_fixes(
        &mut self,
        root: &Path,
        problem: &Problem,
        ask: FixAsk,
        now: Instant,
    ) -> Result<Asked, FixRefused> {
        let (plan, diagnostic) = self
            .diagnosed
            .find(problem)
            .map(|(plan, diagnostic)| (plan.clone(), diagnostic.clone()))
            .ok_or(FixRefused::Unavailable)?;
        let relative = problem.path.clone().ok_or(FixRefused::Unavailable)?;
        let Some(Slot::Running {
            start,
            server,
            roots,
            ..
        }) = self.slots.get(&plan)
        else {
            return Err(FixRefused::Unavailable);
        };
        let document = self
            .documents
            .get(&relative)
            .filter(|document| document.target.as_ref().is_some_and(|t| t.plan == plan))
            .ok_or(FixRefused::Unavailable)?;
        let Life::Open(held) = document.life else {
            return Err(FixRefused::CatchingUp);
        };
        let draft = self.drafts.latest(root, &relative);
        let base = match (document::step(held, draft, now), held, draft) {
            (Step::Idle, Held::Disk(stamp), _) => stamp,
            (Step::Idle, Held::Draft(_), Some(draft)) => Stamp::from(draft.text.as_str()),
            _ => return Err(FixRefused::CatchingUp),
        };
        let uri = file_uri(&root.join(&relative)).map_err(|_| FixRefused::Unavailable)?;
        let start = *start;
        let reply = self.reply(&plan, start);
        let work = find(
            server.client.clone(),
            params(uri, diagnostic),
            Arc::clone(roots),
            relative.clone(),
        )
        .map(move |found| {
            reply.send(Event::Fixes { ask, found });
        })
        .boxed();
        self.pending.push(Pending::now(start, work));
        Ok(Asked {
            ask,
            plan,
            root: root.to_path_buf(),
            relative,
            base,
        })
    }

    pub(super) fn offered(&mut self, ask: FixAsk, found: Found) -> bool {
        let Some(fixing) = self.fixing.as_mut().filter(|fixing| {
            fixing.state == FixState::Asking
                && fixing.asked.as_ref().is_some_and(|asked| asked.ask == ask)
        }) else {
            return false;
        };
        fixing.state = match found {
            Ok(offers) => FixState::Offered(offers),
            Err(reason) => FixState::Failed(reason),
        };
        true
    }

    pub(in crate::features::editor) fn chosen_fix(
        &self,
        choice: usize,
    ) -> Result<QuickFix, FixRefused> {
        let Some(Fixing {
            asked: Some(asked),
            problem,
            state: FixState::Offered(offers),
        }) = &self.fixing
        else {
            return Err(FixRefused::Unavailable);
        };
        let offer = offers.get(choice).ok_or(FixRefused::Unavailable)?;
        Ok(QuickFix {
            title: offer.title.clone(),
            root: asked.root.clone(),
            relative: asked.relative.clone(),
            line: problem.line,
            base: asked.base,
            edits: offer.edits.clone(),
        })
    }

    pub(in crate::features::editor) fn wait_for_draft(&mut self, fix: QuickFix) {
        if let Some(fixing) = &mut self.fixing {
            fixing.state = FixState::Opening(fix);
        }
    }

    pub(in crate::features::editor) fn settle_fix(&mut self, outcome: Result<String, FixRefused>) {
        if let Some(fixing) = &mut self.fixing {
            fixing.state = match outcome {
                Ok(title) => FixState::Applied(title),
                Err(refused) => FixState::Refused(refused),
            };
        }
    }

    pub(super) fn abandon_fixes_of(&mut self, plan: &ServerPlan) {
        self.diagnosed.forget_source(plan);
        let Some(fixing) = &mut self.fixing else {
            return;
        };
        let asked_here = fixing
            .asked
            .as_ref()
            .is_some_and(|asked| asked.plan == *plan);
        if asked_here
            && matches!(
                fixing.state,
                FixState::Asking | FixState::Offered(_) | FixState::Opening(_)
            )
        {
            fixing.state = FixState::Refused(FixRefused::Unavailable);
        }
    }

    pub(super) fn forget_fixes_at(&mut self, path: &Path) {
        self.diagnosed.forget_path(path);
        let asked_here = self
            .fixing
            .as_ref()
            .and_then(|fixing| fixing.asked.as_ref())
            .is_some_and(|asked| asked.relative == path);
        if asked_here {
            self.fixing = None;
        }
    }
}
