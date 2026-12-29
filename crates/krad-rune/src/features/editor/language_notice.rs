use super::{lsp::Notice, Model};
use crate::{
    ui::{
        tokens::{button, close_icon},
        widgets::{hair, label, strip, MUTED, RED, SUB, WHITE},
    },
    State,
};
use rune::{row, El, Tx};
use std::path::Path;

const HEIGHT: f32 = 36.;
const TEXT_SIZE: f32 = 12.5;
const RETRY: &str = "Try again";
const DISMISS: &str = "Hide language server notice";

fn action(title: &str, path: &Path, press: fn(&mut Model, &Path)) -> El {
    let path = path.to_owned();
    row()
        .key("language-notice-action")
        .label(title.to_owned())
        .role("button")
        .focusable(true)
        .press_on_return()
        .center()
        .h(26.)
        .px(10.)
        .radius(6.)
        .fill(hair())
        .child(label(title, TEXT_SIZE, WHITE))
        .on_press(move |s: &mut State, tx: &mut Tx| {
            press(&mut s.home.editor, &path);
            tx.request_poll();
        })
}

pub(super) fn view(m: &Model, path: &Path) -> Option<El> {
    let (message, tone, offer) = match m.language.notice_for(path)? {
        Notice::Missing { message, offer } => (
            message,
            SUB,
            offer.map(|title| action(&title, path, Model::install_language)),
        ),
        Notice::Installing(package) => (
            format!("Installing {package}… This can take a few minutes"),
            SUB,
            None,
        ),
        Notice::Failed(reason) => (
            reason,
            RED,
            Some(action(RETRY, path, Model::retry_language)),
        ),
    };
    let hidden = path.to_owned();
    Some(
        strip(8.)
            .key("language-notice")
            .role("status")
            .label(message.clone())
            .h(HEIGHT)
            .px(18.)
            .child(
                label(&message, TEXT_SIZE, tone)
                    .grow(1.)
                    .min_w(0.)
                    .shrink()
                    .truncate(),
            )
            .children(offer)
            .child(
                button(DISMISS)
                    .size(24., 24.)
                    .child(close_icon(14., MUTED))
                    .on_press(move |s: &mut State| {
                        s.home.editor.language.dismiss_notice(&hidden);
                    }),
            ),
    )
}

impl Model {
    fn install_language(&mut self, path: &Path) {
        let root = self.root.clone();
        self.language.install_for(&root, path);
    }

    fn retry_language(&mut self, path: &Path) {
        let root = self.root.clone();
        self.language.retry(&root, path);
    }
}
