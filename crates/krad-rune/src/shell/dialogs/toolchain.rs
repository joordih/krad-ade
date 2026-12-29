use super::super::{
    content::{caption, item, menu_surface},
    workspace::action,
    Load, Menu, Model,
};
use crate::{
    features::editor::toolchains::Options,
    ui::{self, INK, MUTED},
    Page, State,
};
use krad_domain::{Toolchain, ToolchainSelection};
use rune::{col, row, spacer, text_input, El, Key, ScrollSpec, TextEdit, TextStyle, Tx};
use std::path::PathBuf;

pub(in crate::shell) const SELECT: &str = "Select toolchain…";
const CANCEL: &str = "Cancel";
const FILTER: &str = "toolchain-search";
const AUTO: &str = "Automatic";
const CHECK: &str = "Check version";
const BROWSE: &str = "Browse…";
const SCAN: &str = "Rescan";
const WIDTH: f32 = 488.;
const HEIGHT: f32 = 460.;
const MARGIN: f32 = 12.;

#[derive(Default)]
pub(in crate::shell) struct Picker {
    target: Option<(String, PathBuf, PathBuf)>,
    options: Load<Options>,
    saving: Load<()>,
    filter: TextEdit,
    owner: std::sync::Arc<()>,
}

impl Picker {
    fn busy(&self) -> bool {
        matches!(self.saving, Load::Pending(_))
    }
}

impl Model {
    fn toolchain_target(&self) -> Option<(String, PathBuf, PathBuf)> {
        if self.page != Page::Editor
            || !self.bridge.connected()
            || self.bridge.read_only()
            || self.profile_ready()?.legacy
            || self.bridge.profile_dir.is_none()
        {
            return None;
        }
        let (env, g) = self.local_project()?;
        if self.editor.project_root() != g.root || krad_domain::parse_wsl_path(&g.root).is_some() {
            return None;
        }
        Some((
            env.id.clone(),
            g.root.clone(),
            self.editor.selected_path()?.to_owned(),
        ))
    }

    pub(in crate::shell) fn can_choose_toolchain(&self) -> bool {
        !self.toolchain.busy() && self.toolchain_target().is_some()
    }

    pub(in crate::shell) fn open_toolchain(&mut self, tx: &mut Tx) {
        if !self.can_choose_toolchain() {
            return;
        }
        self.toolchain = Picker {
            target: self.toolchain_target(),
            ..Picker::default()
        };
        self.menu = Menu::Toolchain;
        self.scan_tools(None);
        tx.focus(FILTER, true);
    }

    fn scan_tools(&mut self, entered: Option<PathBuf>) {
        if self.menu != Menu::Toolchain
            || self.toolchain.busy()
            || self.toolchain.target != self.toolchain_target()
        {
            return;
        }
        let Some((_, root, file)) = self.toolchain.target.clone() else {
            return;
        };
        self.toolchain.saving = Load::Idle;
        self.toolchain.filter = TextEdit::default();
        if let Some(search) = self.editor.toolchain_search() {
            self.toolchain
                .options
                .start(move || search.for_file(&root, &file, entered.as_deref()));
        } else {
            self.toolchain.options =
                Load::Failed("Language tools unavailable. Rescan when ready.".into());
        }
    }

    fn browse_tool(&self, tx: &mut Tx) {
        let Some((_, root, _)) = &self.toolchain.target else {
            return;
        };
        let owner = self.toolchain.owner.clone();
        let options = rune::FileDialogOptions {
            title: "Choose a toolchain folder".into(),
            directory: Some(root.clone()),
            ..Default::default()
        };
        tx.open_folder(options, move |s: &mut State, result, tx| {
            let home = &mut s.home;
            if home.menu != Menu::Toolchain
                || !std::sync::Arc::ptr_eq(&owner, &home.toolchain.owner)
                || !home.can_choose_toolchain()
            {
                return;
            }
            match result {
                Ok(Some(path)) => {
                    if let Some(path) = path.to_str() {
                        home.toolchain.filter.replace_text(path);
                        tx.focus(CHECK, true);
                    } else {
                        home.toolchain.saving = Load::Failed("Choose a UTF-8 path.".into());
                    }
                }
                Ok(None) => tx.focus(FILTER, true),
                Err(message) => home.toolchain.saving = Load::Failed(message.to_string()),
            }
        });
    }

    fn choose_tool(&mut self, choice: Option<Toolchain>) {
        if self.menu != Menu::Toolchain
            || !self.can_choose_toolchain()
            || self.toolchain.target != self.toolchain_target()
        {
            return;
        }
        let Some((workspace, _, _)) = &self.toolchain.target else {
            return;
        };
        let Load::Ready(options) = &self.toolchain.options else {
            return;
        };
        self.toolchain.saving = self
            .bridge
            .save_toolchain(workspace.clone(), options, choice);
    }

    pub(in crate::shell) fn poll_toolchain(&mut self, tx: &mut Tx) -> bool {
        if self.toolchain.target.is_none() {
            return false;
        }
        if self.toolchain.saving.poll(tx) {
            if matches!(self.toolchain.saving, Load::Ready(())) {
                if let Load::Ready(options) = &self.toolchain.options {
                    self.editor.restart_language(&options.scope);
                }
                self.toolchain = Picker::default();
                if self.menu == Menu::Toolchain {
                    self.menu = Menu::Closed;
                }
            }
            return true;
        }
        if self.menu != Menu::Toolchain || self.toolchain.target != self.toolchain_target() {
            if !self.toolchain.busy() {
                self.toolchain = Picker::default();
            }
            if self.menu == Menu::Toolchain {
                self.menu = Menu::Closed;
                return true;
            }
            return false;
        }
        self.toolchain.options.poll(tx)
    }
}

fn choice(label: &str, path: &str, selected: bool, tool: Option<Toolchain>) -> El {
    item(selected)
        .role("button")
        .label(format!("{label} {path}"))
        .press_on_return()
        .child(caption(label, INK).truncate_fade().shrink())
        .child(spacer())
        .child(caption(path, MUTED).min_w(0.).shrink().truncate_fade())
        .child(caption(if selected { "✓" } else { "" }, INK))
        .on_press(move |s: &mut State| s.home.choose_tool(tool.clone()))
}

fn list(options: &Options, query: &str) -> El {
    let mut list = col()
        .key("toolchain-list")
        .min_h(0.)
        .shrink()
        .scroll(ScrollSpec::default())
        .child(
            choice(
                AUTO,
                options.candidates.first().map_or("", |t| &t.name),
                matches!(options.selection, ToolchainSelection::Auto),
                None,
            )
            .key(AUTO),
        );
    let query = query.trim().to_lowercase();
    let mut found = false;
    for (i, t) in options
        .entered
        .iter()
        .chain(&options.candidates)
        .enumerate()
    {
        if i > 0 && options.entered.as_ref().is_some_and(|e| e.is_same(t)) {
            continue;
        }
        let path = t
            .path()
            .map_or_else(String::new, |p| p.display().to_string());
        if !query.is_empty() && !format!("{} {path}", t.name).to_lowercase().contains(&query) {
            continue;
        }
        found = true;
        let active = matches!(&options.selection,ToolchainSelection::Chosen(c) if c.is_same(t));
        list = list
            .child(choice(&t.name, &path, active, Some(t.clone())).key(format!("toolchain-{i}")));
    }
    if !found {
        list = list.child(
            caption("No matches. Enter a path or browse for a folder.", MUTED)
                .wrap()
                .padding(8.),
        );
    }
    list
}

pub(in crate::shell) fn view(m: &Model, width: f32, height: f32) -> El {
    let picker = &m.toolchain;
    let w = WIDTH.min((width - 2. * MARGIN).max(0.));
    let mut panel = menu_surface()
        .key("toolchain-dialog")
        .role("dialog")
        .label(SELECT)
        .absolute((width - w) / 2., MARGIN)
        .w(w)
        .max_h(HEIGHT.min((height - 2. * MARGIN).max(0.)))
        .padding(MARGIN)
        .gap(8.);
    let title = if let Load::Ready(options) = &picker.options {
        format!("{} · {}", options.name, options.scope.folder().display())
    } else {
        "Select toolchain".into()
    };
    panel = panel.child(caption(&title, INK).key("toolchain-title").truncate_fade());
    if picker.busy() {
        return panel.child(caption("Saving…", MUTED));
    }
    panel = panel.child(
        text_input(&picker.filter, TextStyle::new(14., 400.))
            .key(FILTER)
            .label("Search or enter an absolute path")
            .single_line()
            .h(36.)
            .pt(8.)
            .px(8.)
            .radius(6.)
            .fill(crate::ui::theme::color(ui::BACKDROP))
            .color(crate::ui::theme::color(INK))
            .placeholder(
                "Search or enter an absolute path…",
                crate::ui::theme::color(MUTED),
            )
            .on_edit(|s: &mut State| &mut s.home.toolchain.filter)
            .on_input_key(|_: &mut State, event, _| event.key == Key::Enter),
    );
    let path = PathBuf::from(picker.filter.text.trim());
    if krad_domain::is_rooted(&path) {
        panel = panel.child(
            row()
                .key("toolchain-check")
                .items_center()
                .gap(6.)
                .child(
                    caption(
                        "Checking runs the tool at this path to read its version.",
                        MUTED,
                    )
                    .min_w(0.)
                    .shrink()
                    .wrap(),
                )
                .child(
                    action(CHECK)
                        .press_on_return()
                        .on_press(move |s: &mut State| s.home.scan_tools(Some(path.clone()))),
                ),
        );
    }
    panel = panel.child(match &picker.options {
        Load::Ready(options) => list(options, &picker.filter.text),
        Load::Failed(message) => caption(message, MUTED).role("alert").wrap(),
        _ => caption("Finding installed tools…", MUTED).key("toolchain-loading"),
    });
    if let Load::Failed(message) = &picker.saving {
        panel = panel.child(
            caption(message, MUTED)
                .key("toolchain-error")
                .role("alert")
                .wrap(),
        );
    }
    panel.child(
        row()
            .key("toolchain-actions")
            .child(
                action(BROWSE)
                    .press_on_return()
                    .on_press(|s: &mut State, tx: &mut Tx| s.home.browse_tool(tx)),
            )
            .child(
                action(SCAN)
                    .press_on_return()
                    .on_press(|s: &mut State| s.home.scan_tools(None)),
            )
            .child(spacer())
            .child(
                action(CANCEL)
                    .press_on_return()
                    .on_press(|s: &mut State| s.home.menu = Menu::Closed),
            ),
    )
}

#[cfg(test)]
#[path = "../../../tests/flows/shell_toolchain.rs"]
mod tests;
