use super::{agent, Load, Model};
use crate::{
    shell::{content::caption, workspace::action},
    ui::{theme::color, INK, MUTED, SELECTED},
    State,
};
use krad_domain::{AgentPreset, ModelId, SourceEntry, DEFAULT_DOCS_FOLDER, VAULT_DIR};
use krad_host::HostLink;
use rune::{col, row, El, ScrollSpec, TextEdit, Tx};
use std::path::Path;

pub(super) const FOLDER: &str = "Notes folder";
const TOPICS: [&str; 6] = [
    "Overview",
    "Architecture",
    "Glossary",
    "Decisions",
    "How-to guides",
    "API reference",
];
const KEEP: &str = "Keep notes I edited";

#[derive(Default)]
pub(in crate::shell) struct Form {
    pub(super) folder: TextEdit,
    topics: [bool; 6],
    sources: Load<Vec<(SourceEntry, bool)>>,
    keep: bool,
    edited: Vec<String>,
}

fn read(root: &Path) -> Result<Vec<(SourceEntry, bool)>, String> {
    let host = &HostLink::Local;
    let picked = krad_repo::read_docs_sources(host, root)
        .map_err(|e| e.to_string())?
        .map(|items| items.into_iter().collect::<std::collections::HashSet<_>>());
    let entries = krad_repo::docs_source_candidates(host, root).map_err(|e| e.to_string())?;
    Ok(entries
        .into_iter()
        .map(|entry| {
            let selected = picked
                .as_ref()
                .is_none_or(|paths| paths.contains(&entry.relative));
            (entry, selected)
        })
        .collect())
}

pub(in crate::shell) fn tools(m: &Model) -> El {
    let mut bar = row().key("vault-tools").items_center();
    if m.can_use_templates() {
        bar = bar.child(
            action("Generate docs…")
                .key("vault-generate")
                .press_on_return()
                .on_press(open),
        );
    }
    bar.child(
        action("Reload")
            .key("vault-reload")
            .press_on_return()
            .on_press(|s: &mut State| s.home.reset_notes()),
    )
}

fn open(s: &mut State, tx: &mut Tx) {
    let m = &mut s.home;
    if !m.can_use_templates() {
        return;
    }
    let Some(notes) = m.notes() else { return };
    let mut form = Form {
        topics: [true, true, true, true, false, false],
        keep: true,
        edited: notes.edited_docs().collect(),
        ..Form::default()
    };
    form.folder.replace_text(DEFAULT_DOCS_FOLDER);
    m.open_agent(tx);
    let Some((_, root)) = m.templates.project.clone() else {
        return;
    };
    form.sources.start(move || read(&root));
    if let Some(preset) = m.templates.agent.preset {
        m.bridge.request_models(preset);
    }
    m.templates.agent.docs = Some(form);
    tx.focus(FOLDER, false);
    tx.request_poll();
}

impl Form {
    pub(super) fn poll(&mut self, tx: &mut Tx) -> bool {
        self.sources.poll(tx)
    }

    pub(super) fn validate(&self) -> Result<(), &'static str> {
        let folder = self.folder.text.trim();
        if !folder.is_empty()
            && (folder.contains(['\\', ':'])
                || folder.chars().any(char::is_control)
                || folder
                    .split('/')
                    .any(|p| matches!(p.trim(), "" | ".." | ".")))
        {
            return Err("Choose a relative folder inside docs/notes.");
        }
        if !self.topics.contains(&true) {
            return Err("Select at least one topic.");
        }
        match &self.sources {
            Load::Ready(entries) if entries.iter().any(|(_, selected)| *selected) => Ok(()),
            Load::Ready(_) => Err("Select at least one source."),
            Load::Failed(_) => Err("Could not read project sources."),
            _ => Err("Loading sources…"),
        }
    }

    pub(super) fn build(
        &self,
        preset: AgentPreset,
        model: Option<&ModelId>,
    ) -> (String, Option<Vec<String>>) {
        let Load::Ready(entries) = &self.sources else {
            return (String::new(), None);
        };
        let sources: Vec<_> = entries
            .iter()
            .filter(|(_, selected)| *selected)
            .map(|(entry, _)| entry.relative.clone())
            .collect();
        let topics: Vec<_> = TOPICS
            .into_iter()
            .zip(self.topics)
            .filter(|(_, selected)| *selected)
            .map(|(title, _)| title.to_owned())
            .collect();
        let keep = if self.keep {
            self.edited.as_slice()
        } else {
            &[]
        };
        let prompt = krad_domain::docs_prompt(
            &topics,
            &self.folder.text,
            &sources,
            keep,
            preset.display_name(),
            model,
        );
        (prompt, Some(sources))
    }

    pub(super) fn view(&self) -> El {
        let mut body = col().gap(6.).child(caption("Notes to generate", MUTED));
        for (i, titles) in TOPICS.chunks(3).enumerate() {
            let mut line = row().key(format!("topics-{i}")).gap(4.);
            for (j, &title) in titles.iter().enumerate() {
                let index = i * 3 + j;
                line = line.child(toggle(title, self.topics[index]).grow(1.).on_press(
                    move |s: &mut State| {
                        if let Some(f) = &mut s.home.templates.agent.docs {
                            f.topics[index] = !f.topics[index];
                        }
                    },
                ));
            }
            body = body.child(line);
        }
        body = body
            .child(
                row()
                    .items_center()
                    .gap(6.)
                    .child(caption(VAULT_DIR, MUTED))
                    .child(agent::field(&self.folder, FOLDER, "Vault root").grow(1.)),
            )
            .child(toggle(KEEP, self.keep).on_press(|s: &mut State| {
                if let Some(f) = &mut s.home.templates.agent.docs {
                    f.keep = !f.keep;
                }
            }));
        match &self.sources {
            Load::Ready(entries) => body
                .child(caption(
                    "Project sources · saved when you start the agent",
                    MUTED,
                ))
                .child(source_list(entries.len())),
            Load::Failed(error) => body.child(caption(error, MUTED).wrap()),
            _ => body,
        }
    }
}

fn toggle(title: &'static str, selected: bool) -> El {
    let item = action(title)
        .role("checkbox")
        .checked(selected)
        .press_on_return();
    if selected {
        item.fill(color(SELECTED)).child(caption("  ✓", INK))
    } else {
        item
    }
}

fn source_list(count: usize) -> El {
    col()
        .key("docs-sources")
        .h(156.)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .growth(rune::GrowthSpec::default())
                .virtual_rows(
                    count,
                    32.,
                    |_: &State, i| format!("source-{i}").into(),
                    |s: &State, i| {
                        let Some(Form {
                            sources: Load::Ready(entries),
                            ..
                        }) = &s.home.templates.agent.docs
                        else {
                            return col();
                        };
                        let Some((entry, selected)) = entries.get(i) else {
                            return col();
                        };
                        let name = if entry.is_dir {
                            format!("{}  ·  {}", entry.relative, entry.children)
                        } else {
                            entry.relative.clone()
                        };
                        row()
                            .key(format!("source-{i}"))
                            .role("checkbox")
                            .label(name.clone())
                            .checked(*selected)
                            .focusable(true)
                            .press_on_return()
                            .items_center()
                            .h(32.)
                            .gap(8.)
                            .px(8.)
                            .radius(6.)
                            .hover_fill(color(SELECTED))
                            .child(caption(if *selected { "✓" } else { "○" }, MUTED).w(16.))
                            .child(caption(&name, INK).min_w(0.).shrink().truncate_fade())
                            .on_press(move |s: &mut State| {
                                if let Some(Form {
                                    sources: Load::Ready(entries),
                                    ..
                                }) = &mut s.home.templates.agent.docs
                                {
                                    if let Some((_, selected)) = entries.get_mut(i) {
                                        *selected = !*selected;
                                    }
                                }
                            })
                    },
                ),
        )
}
