use super::{
    badge_letter, button, heading, panel, space, state::changes_of, strip, Environment, Model,
    OpenChanges, State,
};
use crate::features::session::Comparison;
use krad_domain::{Variant, VariantId, VariantRun, VariantRunId};
use rune::{El, Tx};
use std::path::PathBuf;

#[derive(Clone)]
pub(super) struct Selection {
    run: VariantRunId,
    attempt: VariantId,
    file: Option<PathBuf>,
}

impl Selection {
    pub(super) fn new(run: &VariantRun, v: &Variant, file: Option<PathBuf>) -> Self {
        Self {
            run: run.id,
            attempt: v.id,
            file,
        }
    }
}

pub(crate) struct Diff {
    pub(crate) comparison: Comparison,
    target: OpenChanges,
    selection: Selection,
    title: String,
    opening_chat: bool,
}

impl Diff {
    pub(super) fn view(&self, width: f32) -> El {
        let mut bar = strip(10.)
            .px(12.)
            .h(52.)
            .child(
                button("Back to variants", 30., 10., false)
                    .key("variant-back")
                    .focusable(true)
                    .on_press(|s: &mut State| {
                        s.home.variants.close_diff();
                    }),
            )
            .child(heading(&self.title, 14.).min_w(0.).shrink().truncate())
            .child(space());
        if self.target.terminal.is_some() {
            bar = bar.child(
                button("Open chat", 30., 10., false)
                    .key("variant-chat")
                    .focusable(true)
                    .on_press(|s: &mut State| {
                        let model = &mut s.home.variants;
                        if let Some(diff) = &mut model.diff {
                            diff.opening_chat = true;
                            let target = diff.target.clone();
                            model.open_changes(target);
                        }
                    }),
            );
        }
        bar = bar.child(
            button("Refresh", 30., 10., false)
                .key("variant-refresh")
                .focusable(true)
                .on_press(|s: &mut State| {
                    let model = &mut s.home.variants;
                    if let Some(diff) = &model.diff {
                        let mut selection = diff.selection.clone();
                        selection.file = diff.comparison.changes.selected_path().map(PathBuf::from);
                        model.request_diff(diff.target.clone(), selection);
                    }
                }),
        );
        panel()
            .key("variant-comparison")
            .grow(1.)
            .min_w(0.)
            .h_full()
            .child(bar.key("variant-comparison-header"))
            .child(self.comparison.view(width).key("variant-comparison-body"))
    }
}

impl Model {
    pub(super) fn request_diff(&mut self, target: OpenChanges, selection: Selection) {
        self.pending_diff = Some((target.clone(), selection));
        self.open_changes(target);
    }

    pub(crate) fn poll_diff(&mut self, tx: &mut Tx) -> bool {
        self.diff
            .as_mut()
            .is_some_and(|diff| diff.comparison.poll(tx))
    }

    pub(crate) fn enter_worktree(&mut self, env: &Environment, target: &OpenChanges) -> bool {
        if self
            .pending_diff
            .as_ref()
            .is_some_and(|(waiting, _)| waiting != target)
        {
            return false;
        }
        let Some((_, selection)) = self.pending_diff.take() else {
            return self
                .diff
                .as_mut()
                .is_some_and(|d| d.target == *target && std::mem::take(&mut d.opening_chat));
        };
        let Some((run, _, _)) = self.current(env, self.runs(env)) else {
            return false;
        };
        if self.launching || run.id != selection.run || self.blocked(&env.id).is_some() {
            return false;
        }
        let Some((index, v)) = run
            .variants
            .iter()
            .enumerate()
            .find(|(_, v)| v.id == selection.attempt)
        else {
            return false;
        };
        if changes_of(&env.id, run, v).as_ref() != Some(target) {
            return false;
        }
        let base = (target.group != run.group).then(|| run.base_root.clone());
        if [&target.root, &run.base_root]
            .into_iter()
            .any(|path| !path.is_absolute() || krad_domain::parse_wsl_path(path).is_some())
        {
            self.open_failed();
            return false;
        }
        let title = format!(
            "Variant {} · {}",
            badge_letter(index),
            v.worktree
                .as_ref()
                .filter(|_| base.is_some())
                .map_or("Base working tree", |w| w.branch.as_str())
        );
        let mut comparison = Comparison::default();
        comparison.start(target.root.clone(), base, selection.file.clone());
        self.diff = Some(Diff {
            comparison,
            selection,
            title,
            target: target.clone(),
            opening_chat: false,
        });
        false
    }
}
