use crate::features::extension_view;
use crate::runtime::extensions::{MenuEntry, MenuPlace};
use crate::shell::content::{caption, item, menu_surface};
use crate::shell::{Menu, Model};
use crate::ui::plain_text::plain_title;
use crate::ui::INK;
use crate::State;
use krad_palette::tokens::SPACE_1_5;
use rune::{El, ScrollSpec, Tx};
use std::path::PathBuf;

const KEY: &str = "extension-file-menu";
const WIDTH: f32 = 224.;
const ROW: f32 = 32.;

fn choice(index: usize, entry: &MenuEntry) -> El {
    let title = plain_title(&entry.title);
    let entry = entry.clone();
    item(false)
        .key(format!("extension-menu-{index}"))
        .role("menuitem")
        .label(title.clone())
        .press_on_return()
        .children(
            entry
                .icon
                .map(|named| extension_view::glyph(named).color(crate::ui::theme::color(INK))),
        )
        .child(caption(&title, INK).truncate())
        .on_press(move |s: &mut State, tx: &mut Tx| s.home.run_extension_entry(&entry, tx))
}

pub(in crate::shell) fn entries(m: &Model, place: &MenuPlace) -> Vec<El> {
    let offered = m.extensions.menu(place);
    let shown = offered.iter().enumerate();
    shown.map(|(index, entry)| choice(index, entry)).collect()
}

pub(in crate::shell) fn view(m: &Model, (x, y): (f32, f32), width: f32, height: f32) -> El {
    let shown = m
        .extension_target
        .as_ref()
        .map_or_else(Vec::new, |place| entries(m, place));
    let rows = f32::from(u8::try_from(shown.len()).unwrap_or(u8::MAX));
    let menu_height = rows * ROW + 2. * SPACE_1_5;
    let width_left = (width - WIDTH).max(0.);
    let height_left = (height - menu_height).max(0.);
    menu_surface()
        .key(KEY)
        .role("menu")
        .label("File actions")
        .focus_group()
        .no_focus_follows()
        .absolute(
            x.clamp(0., width_left),
            (y - crate::ui::BAR_HEIGHT).clamp(0., height_left),
        )
        .w(WIDTH.min(width))
        .max_h(height)
        .scroll(ScrollSpec::default())
        .padding(SPACE_1_5)
        .children(shown)
}

impl Model {
    fn run_extension_entry(&mut self, entry: &MenuEntry, tx: &mut Tx) {
        if matches!(self.menu, Menu::GroupRail { .. }) {
            self.dismiss_removal(tx);
        }
        self.menu = Menu::Closed;
        let target = Some(entry.target.clone());
        if let Err(reason) = self.extensions.run_command(entry.command.clone(), target) {
            tracing::debug!(reason, "extension menu command not run");
        }
    }

    pub(crate) fn open_file_menu(&mut self, path: PathBuf, is_folder: bool, (x, y): (f32, f32)) {
        let place = if is_folder {
            MenuPlace::Folder(path)
        } else {
            MenuPlace::File(path)
        };
        if self.extensions.menu(&place).is_empty() {
            return;
        }
        self.extension_target = Some(place);
        self.menu = Menu::ExtensionFile { x, y };
    }
}
