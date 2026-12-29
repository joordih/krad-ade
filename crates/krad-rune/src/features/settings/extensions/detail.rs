use super::install::Busy;
use super::{action, card, divider, edit_settings, label, program, strip, values, Model, State};
use super::{plain_text, plain_title, SUB, WHITE};
use crate::ui::Load;
use krad_domain::ExtensionEntry;
use krad_extensions::api::manifest::{
    ExtensionManifest, Launch, Permission, Placement, ToolEffect,
};
use krad_extensions::{Inspected, Trust};
use rune::{col, spacer, El};
use std::sync::Arc;

const REMOVAL: &str = "This removes the extension with its settings and secrets. Files cloned by Krad are deleted, and a local folder stays on disk.";
const TRUSTING: &str = "Extensions can run code with your permissions. Trust only files you know. Apply saves this decision.";

fn program_lines(manifest: &ExtensionManifest, lines: &mut Vec<String>) {
    let Some(program) = &manifest.program else {
        return;
    };
    lines.push(
        match program.placement {
            Placement::App => "Program runs on this computer.",
            Placement::Environment => "Program runs on each environment host.",
        }
        .into(),
    );
    lines.push(match &program.launch {
        Launch::Runtime { runtime, args } => {
            plain_text(&format!("Starts with {runtime} {}", args.join(" ")))
        }
        Launch::Binary { .. } => "Launches its own executable.".into(),
    });
    for permission in &program.permissions {
        lines.push(
            match permission {
                Permission::Terminals => {
                    "May run any command in terminals, including on SSH hosts."
                }
                Permission::RunCommands => "May run commands from other extensions.",
            }
            .into(),
        );
    }
    if !manifest.contributes.host_kinds.is_empty() {
        lines.push("May run local commands to reach remote hosts.".into());
    }
}

fn declared(manifest: &ExtensionManifest) -> [(&'static str, Vec<String>); 8] {
    let c = &manifest.contributes;
    [
        (
            "Commands",
            c.commands.iter().map(|x| x.title.clone()).collect(),
        ),
        ("Views", c.views.iter().map(|x| x.title.clone()).collect()),
        (
            "Titlebar buttons",
            c.titlebar_items.iter().map(|x| x.title.clone()).collect(),
        ),
        (
            "Menu entries",
            c.menus.iter().map(|x| x.command.to_string()).collect(),
        ),
        (
            "Keyboard shortcuts",
            c.keybindings
                .iter()
                .map(|x| x.command.to_string())
                .collect(),
        ),
        (
            "Tools for agents",
            c.tools
                .iter()
                .map(|tool| match tool.effect {
                    ToolEffect::ReadOnly => {
                        format!("{} (says it only reads)", tool.name)
                    }
                    ToolEffect::Destructive => format!("{} (changes things)", tool.name),
                })
                .collect(),
        ),
        (
            "Host types",
            c.host_kinds.iter().map(|x| x.title.clone()).collect(),
        ),
        (
            "Secrets",
            c.secrets.iter().map(|x| x.title.clone()).collect(),
        ),
    ]
}

fn details(item: &Inspected) -> Vec<String> {
    let mut lines = Vec::new();
    let mut lists: Vec<(&str, Vec<String>)> = Vec::new();
    if let Some(manifest) = item.manifest() {
        lines.push(plain_title(&format!(
            "{} · {}",
            manifest.name, manifest.version
        )));
        if let Some(description) = &manifest.description {
            lines.push(plain_text(description));
        }
        program_lines(manifest, &mut lines);
        lists.extend(declared(manifest));
    }
    let s = &item.summary;
    lists.extend([
        ("Languages", s.languages.clone()),
        ("Servers", s.servers.clone()),
        ("Runtimes", s.server_runtimes.clone()),
        ("Toolchains", s.toolchains.clone()),
        ("Locators", s.locators.clone()),
    ]);
    for (name, values) in lists {
        if !values.is_empty() {
            let values: Vec<String> = values.iter().map(|value| plain_title(value)).collect();
            lines.push(format!("{name} · {}", values.join(", ")));
        }
    }
    lines
}

fn trust_section(m: &Model, item: &Arc<Inspected>) -> El {
    if !m.accepts(item) {
        return label(
            "Already registered or preferences changed. Go back and inspect again.",
            13.,
            SUB,
        )
        .wrap();
    }
    if item.trust() == Trust::Trusted {
        return label("Files match the trusted fingerprint.", 13., SUB);
    }
    let title = if m.extensions.target.is_none() {
        "Trust and add"
    } else {
        "Trust these files"
    };
    let checked = Arc::clone(item);
    col()
        .gap(8.)
        .child(divider())
        .child(label(TRUSTING, 14., WHITE).wrap())
        .child(
            strip(0.).child(
                action("extension-trust", title)
                    .on_press(move |s: &mut State| edit_settings(s, |m| m.approve(&checked))),
            ),
        )
}

fn managed(m: &Model) -> Option<(usize, &ExtensionEntry)> {
    let index = m.extensions.target?;
    Some((index, m.settings.extensions.get(index)?))
}

fn removal(entry: &ExtensionEntry) -> El {
    let id = entry.id.clone();
    card()
        .key("extension-removal")
        .py(16.)
        .gap(10.)
        .child(label(REMOVAL, 14., WHITE).wrap())
        .child(
            strip(8.)
                .child(spacer())
                .child(
                    action("extension-remove-cancel", "Cancel").on_press(|s: &mut State| {
                        edit_settings(s, |m| m.extensions.is_removing = false);
                    }),
                )
                .child(
                    action("extension-remove-confirm", "Remove extension").on_press(
                        move |s: &mut State| edit_settings(s, |m| m.remove_extension(&id)),
                    ),
                ),
        )
}

fn controls(m: &Model) -> Option<El> {
    let (index, entry) = managed(m)?;
    if m.installer.busy() == Some(&Busy::Extension(entry.id.clone())) {
        return Some(label("Working…", 13., SUB).key("extension-working"));
    }
    if m.extensions.is_removing {
        return Some(removal(entry));
    }
    let mut row = strip(8.).key("extension-controls");
    if m.can_install() {
        if m.installer.can_update(entry) {
            let id = entry.id.clone();
            row = row.child(
                action("extension-update", "Update")
                    .on_press(move |s: &mut State| edit_settings(s, |m| m.update_extension(&id))),
            );
        }
        row = row.child(
            action("extension-remove", "Remove…").on_press(|s: &mut State| {
                edit_settings(s, |m| m.extensions.is_removing = true);
            }),
        );
    }
    if entry.trusted.is_some() && m.editable() {
        let original = entry.clone();
        row = row.child(action("extension-revoke", "Revoke trust").on_press(
            move |s: &mut State| {
                edit_settings(s, |m| {
                    m.change_entry(index, &original, |e| e.trusted = None);
                    m.review_entry(index);
                });
            },
        ));
    }
    Some(row)
}

fn inspected(m: &Model, item: &Arc<Inspected>) -> El {
    let mut body = card()
        .key("extension-files")
        .py(16.)
        .gap(8.)
        .child(label(item.entry.id.as_ref(), 16., WHITE))
        .child(label(&item.folder.display().to_string(), 13., SUB).wrap());
    for line in details(item) {
        body = body.child(label(&line, 13., WHITE).wrap());
    }
    body.child(label(&format!("Fingerprint · {}", item.fingerprint.0), 12., SUB).wrap())
        .child(trust_section(m, item))
}

pub(super) fn view(m: &Model) -> El {
    let body = match &m.extensions.review {
        Load::Ready(item) => inspected(m, item),
        Load::Failed(error) => label(error, 14., SUB).key("extension-files-problem").wrap(),
        _ => label("Checking extension files…", 14., SUB).key("extension-files-checking"),
    };
    col()
        .gap(20.)
        .child(body)
        .children(program::view(m))
        .children(program::shortcuts(m))
        .children(values::view(m))
        .children(controls(m))
}
