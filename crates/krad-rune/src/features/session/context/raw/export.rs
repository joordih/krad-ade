use super::{button, inspector, label, El, Filter, Inspector, Load, Parts, State, Tx, DIM, SOFT};
use crate::ui::glyphs::{Glyph, Mark};
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::sync::Arc;

const SAVE: &str = "Export context";
const SAVE_FILTER: &str = "Export filtered context";
const ICON: Mark = Mark::new(
    Glyph::Download,
    "M8 1.5v9M4.5 7 8 10.5 11.5 7M2 10.5V14h12v-3.5",
);

#[derive(Default)]
pub(in crate::features::session::context) struct Export {
    choosing: bool,
    result: Load<Filter>,
}

impl Export {
    pub(super) fn choosing(&self) -> bool {
        self.choosing
    }

    pub(in crate::features::session::context) fn poll(&mut self, tx: &mut Tx) -> bool {
        self.result.poll(tx)
    }

    pub(in crate::features::session::context) fn status(&self) -> Option<El> {
        let (key, message) = match &self.result {
            Load::Idle => return None,
            Load::Pending(_) => ("context-saving", "Saving context…"),
            Load::Ready(Filter::Messages) => ("context-saved", "Messages saved"),
            Load::Ready(Filter::Tools) => ("context-saved", "Tool output saved"),
            Load::Ready(_) => ("context-saved", "Context saved"),
            Load::Failed(reason) => ("context-save-error", reason.as_str()),
        };
        Some(label(message, 12., SOFT).key(key).role("status").wrap())
    }
}

pub(in crate::features::session::context) fn download(
    c: &Inspector,
    viewer: Option<&super::Viewer>,
) -> Option<El> {
    let (key, filter) = if let Some(viewer) = viewer {
        if viewer.entries.is_empty() {
            return None;
        }
        (SAVE_FILTER, Some(viewer.filter))
    } else {
        if c.parts.list.is_empty() {
            return None;
        }
        (SAVE, None)
    };
    let busy = c.export.choosing || matches!(c.export.result, Load::Pending(_));
    let mut control = button(key)
        .size(24., 24.)
        .disabled(busy)
        .press_on_return()
        .help("Save available text locally. May include private messages and tool output.")
        .child(crate::ui::tokens::icon(
            ICON,
            16.,
            if busy { DIM } else { SOFT },
        ));
    if !busy {
        control = control.on_press(move |s: &mut State, tx: &mut Tx| choose(s, tx, key, filter));
    }
    Some(control)
}

fn choose(s: &mut State, tx: &mut Tx, key: &'static str, filter: Option<Filter>) {
    let Some(c) = inspector(s) else { return };
    if c.export.choosing || matches!(c.export.result, Load::Pending(_)) {
        return;
    }
    let snapshot = Arc::clone(&c.parts);
    c.export.choosing = true;
    c.export.result = Load::Idle;
    let section = filter.unwrap_or_default();
    let options = rune::FileDialogOptions {
        title: format!(
            "Save {} as plain text · May contain private data",
            section.name()
        ),
        file_name: Some(format!("krad-{}.txt", section.name())),
        add_to_recent: false,
        ..Default::default()
    }
    .filter("Text", &["txt"])
    .confirm_label("Save");
    tx.save_file(options, move |s: &mut State, answer, tx| {
        let Some(c) = inspector(s) else { return };
        if !c.export.choosing || !Arc::ptr_eq(&snapshot, &c.parts) {
            return;
        }
        c.export.choosing = false;
        if filter != c.viewer.as_ref().map(|viewer| viewer.filter) {
            return;
        }
        tx.focus(key, true);
        match answer {
            Ok(Some(path)) => {
                c.export
                    .result
                    .start(move || save(&path, &snapshot, section).map(|()| section));
                tx.wake_after(std::time::Duration::ZERO);
            }
            Ok(None) => {}
            Err(error) => {
                c.export.result = Load::Failed(format!("Could not choose a file: {error}"));
            }
        }
    });
}

impl Filter {
    fn name(self) -> &'static str {
        match self {
            Self::All => "context",
            Self::Messages => "messages",
            Self::Tools => "tools",
            Self::System => "system",
        }
    }
}

fn save(path: &Path, parts: &Parts, filter: Filter) -> Result<(), String> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            "This file already exists. Choose a new name.".to_owned()
        } else {
            format!("Could not create the file: {error}")
        }
    })?;
    if let Err(error) = write_context(BufWriter::new(file), parts, filter) {
        let _ = std::fs::remove_file(path);
        return Err(format!("Could not save context: {error}"));
    }
    Ok(())
}

fn write_context(mut out: impl Write, parts: &Parts, filter: Filter) -> io::Result<()> {
    writeln!(out, "Krad · {}", filter.name())?;
    writeln!(out, "Loaded text only. Part token counts are estimates.")?;
    if parts.first_message > 0 {
        writeln!(
            out,
            "Earlier messages omitted: {} of {}",
            parts.first_message, parts.total_messages
        )?;
    }
    if let Some(tokens) = parts.context.tokens {
        writeln!(out, "Full context reported by provider: {tokens} tokens")?;
    }
    if let Some(limit) = parts.context.window {
        writeln!(out, "Context window: {limit} tokens")?;
    }
    for part in &parts.list {
        let (section, title) = match part.kind {
            0 => (Filter::Messages, "User"),
            1 => (Filter::Messages, "Assistant"),
            _ => (Filter::Tools, "Tool"),
        };
        if filter == Filter::All || filter == section {
            writeln!(
                out,
                "\n--- {title} · {} · ~{} tokens ---",
                part.path, part.count
            )?;
            writeln!(out, "{}", part.text())?;
        }
    }
    out.flush()
}
