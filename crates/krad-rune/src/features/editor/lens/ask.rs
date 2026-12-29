use super::{
    super::{Model, Problem},
    tone,
};
use crate::{
    ui::widgets::{hair, label, strip, BODY},
    State,
};
use krad_domain::ProblemSeverity;
use rune::{El, Tx};

const LENS_GAP: f32 = 24.;
const LENS_FONT_SIZE: f32 = 12.5;
const ASK_GAP: f32 = 10.;
const ASK_HEIGHT: f32 = 20.;
const ASK_PAD_X: f32 = 8.;
const ASK_RADIUS: f32 = 5.;
const ASK_FONT_SIZE: f32 = 12.;
const ASK_LABEL: &str = "Ask the agent";

pub(in crate::features::editor) fn ask_key(index: usize) -> String {
    format!("editor-ask-{index}")
}

const fn severity_name(severity: ProblemSeverity) -> &'static str {
    match severity {
        ProblemSeverity::Error => "error",
        ProblemSeverity::Warning => "warning",
        ProblemSeverity::Info => "info",
        ProblemSeverity::Hint => "hint",
    }
}

impl Problem {
    pub(crate) fn reference(&self) -> String {
        let place = self.path.as_deref().map(|path| match self.line {
            Some(line) => format!("{}:{line}", path.display()),
            None => path.display().to_string(),
        });
        let diagnostic = format!("{}: {}", severity_name(self.severity), self.message);
        match place {
            Some(place) => format!("{place} · {diagnostic}"),
            None => diagnostic,
        }
    }
}

fn action(key: String, title: &'static str) -> El {
    strip(0.)
        .key(key)
        .label(title)
        .role("button")
        .focusable(true)
        .h(ASK_HEIGHT)
        .px(ASK_PAD_X)
        .ml(ASK_GAP)
        .radius(ASK_RADIUS)
        .border(1., hair())
        .hover_fill(hair())
        .child(label(title, ASK_FONT_SIZE, BODY))
}

fn fix_button(index: usize, problem: &Problem) -> El {
    let target = problem.clone();
    action(format!("editor-lens-fix-{index}"), "Quick fix")
        .description(&problem.message)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            let editor = &mut s.home.editor;
            if editor.problem_at(index) == Some(&target) && editor.language.fixable(&target) {
                editor.show_fixes(&target);
                tx.focus("editor-quick-fix-close", false);
            }
        })
}

fn ask_button(index: usize, problem: &Problem) -> El {
    let reference = problem.reference();
    action(ask_key(index), ASK_LABEL).on_press(move |s: &mut State, tx: &mut Tx| {
        s.home.ask_agent(&reference, tx);
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Ask {
    #[default]
    Hidden,
    Offered,
}

impl Ask {
    pub(crate) fn offered(can_ask: bool) -> Self {
        if can_ask {
            Self::Offered
        } else {
            Self::Hidden
        }
    }
}

pub(in crate::features::editor) fn annotation(
    m: &Model,
    ask: Ask,
    index: usize,
    problem: &Problem,
) -> El {
    let message = label(&problem.message, LENS_FONT_SIZE, tone(problem.severity))
        .key(format!("editor-lens-{index}"))
        .ml(LENS_GAP);
    let mut row = strip(0.).child(message);
    if m.language.fixable(problem) {
        row = row.child(fix_button(index, problem));
    }
    if ask == Ask::Offered {
        row.child(ask_button(index, problem))
    } else {
        row
    }
}
