use super::{docs, Menu, Model, Picker};
use crate::{
    runtime::bridge::Bridge,
    runtime::model_id::CustomRule,
    runtime::mutations::agent::Agent,
    shell::{content::caption, workspace::action},
    ui::{self, INK, MUTED},
    State,
};
use krad_domain::{sanitize_worktree_name, AgentPreset};
use rune::{col, row, text_input, El, ScrollSpec, TextEdit, TextStyle, Tx};

pub(in crate::shell) const TITLE: &str = "New agent with a prompt…";
const PROMPT: &str = "What should the agent do?";
const MODEL: &str = "Model ID";
const BRANCH: &str = "Worktree name";
const TREE: &str = "New worktree";
const WORDS: usize = 4;

#[derive(Default)]
pub(in crate::shell) struct Form {
    pub(in crate::shell) open: bool,
    pub(in crate::shell) docs: Option<docs::Form>,
    pub(super) preset: Option<AgentPreset>,
    prompt: TextEdit,
    model: TextEdit,
    tree: bool,
    branch: TextEdit,
}

impl Form {
    pub(super) fn poll(&mut self, tx: &mut Tx) -> bool {
        self.docs.as_mut().is_some_and(|docs| docs.poll(tx))
    }
    fn branch(&self) -> Option<String> {
        if self.branch.text.trim().is_empty() {
            let words = self
                .prompt
                .text
                .split_whitespace()
                .take(WORDS)
                .collect::<Vec<_>>()
                .join("-");
            sanitize_worktree_name(&words).map(|name| name.to_lowercase())
        } else {
            sanitize_worktree_name(self.branch.text.trim())
        }
    }
    pub(in crate::shell) fn plan(
        &self,
        bridge: &Bridge,
    ) -> Result<impl FnOnce() -> Agent + '_, &'static str> {
        let preset = self
            .preset
            .filter(|p| bridge.terminal_agents().any(|a| a == *p))
            .ok_or("Select an available terminal agent.")?;
        let model = if self.model.text.trim().is_empty() {
            None
        } else {
            let rule =
                CustomRule::for_harness(preset).ok_or("This agent uses its default model.")?;
            Some(
                rule.validate(&self.model.text)
                    .map_err(crate::runtime::model_id::CustomProblem::message)?,
            )
        };
        let branch = if self.tree {
            Some(self.branch().ok_or("Enter a valid worktree name.")?)
        } else {
            None
        };
        let prompt = self.prompt.text.trim();
        if let Some(docs) = &self.docs {
            docs.validate()?;
        } else if prompt.is_empty() || prompt.contains('\0') {
            return Err("Enter a task to start a new session.");
        }
        Ok(move || {
            let (prompt, docs_sources) = self.docs.as_ref().map_or_else(
                || (prompt.to_owned(), None),
                |docs| docs.build(preset, model.as_ref()),
            );
            Agent {
                preset,
                prompt,
                model,
                branch,
                docs_sources,
            }
        })
    }
}

impl Model {
    pub(in crate::shell) fn open_agent(&mut self, tx: &mut Tx) {
        if !self.can_use_templates() {
            return;
        }
        let Some((env, group)) = self.local_project() else {
            return;
        };
        let mut defaults = crate::features::chat::start::Model::default();
        self.bridge.sync_defaults(&mut defaults);
        let preset = self
            .bridge
            .terminal_agents()
            .find(|p| *p == defaults.harness)
            .or_else(|| self.bridge.terminal_agents().next());
        let mut agent = Form {
            open: true,
            preset,
            ..Form::default()
        };
        if preset == Some(defaults.harness) {
            if let Some(id) = defaults.choice {
                agent.model.replace_text(id.as_str());
            }
        }
        self.templates = Picker {
            project: Some((env.id.clone(), group.root.clone())),
            agent: Box::new(agent),
            ..Picker::default()
        };
        self.menu = Menu::Templates;
        tx.focus(PROMPT, false);
    }
}

pub(super) fn field(edit: &TextEdit, name: &'static str, hint: &str) -> El {
    let input = text_input(edit, TextStyle::new(14., 400.))
        .key(name)
        .label(name)
        .h(if name == PROMPT { 105. } else { 36. })
        .pt(8.)
        .px(8.)
        .radius(6.)
        .fill(crate::ui::theme::color(ui::BACKDROP))
        .color(crate::ui::theme::color(INK))
        .placeholder(hint.to_owned(), crate::ui::theme::color(MUTED))
        .on_edit(move |s: &mut State| {
            let form = &mut s.home.templates.agent;
            match name {
                docs::FOLDER => &mut form.docs.get_or_insert_default().folder,
                MODEL => &mut form.model,
                BRANCH => &mut form.branch,
                _ => &mut form.prompt,
            }
        });
    if name == PROMPT {
        input
    } else {
        input.single_line()
    }
}

pub(in crate::shell) fn form(m: &Model) -> (El, bool) {
    let form = &m.templates.agent;
    let mut agents = row().key("template-agents").gap(4.).scroll_x();
    for agent in m.bridge.terminal_agents() {
        let selected = Some(agent) == form.preset;
        let mut button =
            action(agent.display_name())
                .press_on_return()
                .on_press(move |s: &mut State| {
                    let f = &mut s.home.templates.agent;
                    if f.preset != Some(agent) {
                        f.model = TextEdit::default();
                        f.preset = Some(agent);
                        if f.docs.is_some() {
                            s.home.bridge.request_models(agent);
                        }
                    }
                });
        if selected {
            button = button.fill(crate::ui::theme::color(ui::SELECTED));
        }
        agents = agents.child(button);
    }
    let mut body = col()
        .min_h(0.)
        .shrink()
        .gap(8.)
        .scroll(ScrollSpec::default())
        .child(agents)
        .child(field(
            &form.model,
            MODEL,
            "Model ID · leave blank for agent default",
        ));
    if let Some(docs) = &form.docs {
        if let Some(preset) = form
            .preset
            .filter(|p| !m.bridge.local_models(*p).is_empty() || !form.model.text.is_empty())
        {
            body = body.child(model_choices(m, preset));
        }
        body = body.child(docs.view().key("docs-form"));
    } else {
        body = body.child(field(&form.prompt, PROMPT, PROMPT)).child(
            action(TREE)
                .role("checkbox")
                .checked(form.tree)
                .press_on_return()
                .on_press(|s: &mut State| {
                    let f = &mut s.home.templates.agent;
                    f.tree = !f.tree;
                })
                .child(caption(if form.tree { "  ✓" } else { "  ○" }, INK)),
        );
    }
    if form.tree {
        body = body.child(field(
            &form.branch,
            BRANCH,
            "Worktree name · defaults to the first four words",
        ));
        if let Some(name) = form.branch() {
            body = body.child(caption(&format!("Branch · {name}"), MUTED).truncate_fade());
        }
    }
    let problem = form.plan(&m.bridge).err();
    if m.bridge.terminal_agents().next().is_none() {
        body = body.child(
            caption(
                "No terminal agents detected. Check your harness settings.",
                MUTED,
            )
            .wrap(),
        );
    } else if let Some(problem) = problem {
        body = body.child(caption(problem, MUTED).key("agent-validation").wrap());
    }
    (body, problem.is_none())
}

fn model_choices(m: &Model, preset: AgentPreset) -> El {
    let mut list = row().key("docs-models").gap(4.).scroll_x().child(
        action("Agent default")
            .press_on_return()
            .on_press(|s: &mut State| s.home.templates.agent.model = TextEdit::default()),
    );
    for (i, offer) in m.bridge.local_models(preset).iter().enumerate() {
        let id = offer.value.clone();
        let mut item = row()
            .key(format!("docs-model-{i}"))
            .role("button")
            .label(id.clone())
            .focusable(true)
            .press_on_return()
            .items_center()
            .px(8.)
            .radius(6.)
            .hover_fill(ui::theme::color(ui::SELECTED))
            .child(caption(&offer.name, INK));
        if id == m.templates.agent.model.text {
            item = item.fill(ui::theme::color(ui::SELECTED));
        }
        list = list.child(
            item.on_press(move |s: &mut State| s.home.templates.agent.model.replace_text(&id)),
        );
    }
    list
}
