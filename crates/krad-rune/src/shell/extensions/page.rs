use crate::features::extension_view;
use crate::runtime::extensions::{Content, Dock};
use crate::runtime::profile::Environment;
use crate::shell::content::{fold, Fold};
use crate::shell::Model;
use crate::ui::plain_text::plain_title;
use crate::ui::tokens::FG;
use crate::ui::widgets::{font, label, panel};
use krad_domain::TerminalId;
use krad_palette::tokens::{SPACE_3, SPACE_5, TEXT_BASE, VIEW_HEADER_H};
use rune::{col, row, El, ScrollSpec};

const LOADING: &str = "Loading…";
const NOT_RUNNING: &str = "Enable this extension in Settings › Extensions to see this tab.";

pub(super) fn body(content: &Content<'_>) -> El {
    match content {
        Content::Loading => extension_view::message(LOADING),
        Content::Shown(view) => extension_view::view(view),
        Content::Failed(problem) => extension_view::message(problem),
    }
}

fn filled(content: El) -> El {
    col()
        .grow(1.)
        .min_h(0.)
        .w_full()
        .pb(SPACE_3)
        .scroll(ScrollSpec::default())
        .child(content.grow(1.).w_full())
}

pub(in crate::shell) fn tab(m: &Model, id: TerminalId) -> El {
    let shown = m.extensions.tab_view(id);
    let content = shown.map_or_else(
        || extension_view::message(NOT_RUNNING),
        |(_, content)| body(&content),
    );
    filled(content).key(format!("extension-tab-{}", id.as_u64()))
}

pub(in crate::shell) fn docked_title(m: &Model, dock: Dock) -> Option<String> {
    let (_, title, _) = m.extensions.docked_view(dock)?;
    Some(plain_title(title))
}

pub(in crate::shell) fn docked(m: &Model, dock: Dock) -> El {
    let shown = m.extensions.docked_view(dock);
    let content = shown.map_or_else(
        || extension_view::message(NOT_RUNNING),
        |(_, _, content)| body(&content),
    );
    filled(content).key("extension-docked")
}

pub(in crate::shell) fn view(m: &Model, env: &Environment, width: f32, fold: Fold) -> El {
    let layout = row()
        .key("extension-page")
        .grow(1.)
        .min_w(0.)
        .children(fold::rail(m, env, fold, width));
    let Some((_, title, content)) = m.extensions.docked_view(Dock::Sidebar) else {
        return layout.child(panel().grow(1.));
    };
    let header = row().h(VIEW_HEADER_H).px(SPACE_5).items_center().child(
        label(&plain_title(title), TEXT_BASE, FG)
            .font(font(TEXT_BASE, 500.))
            .truncate(),
    );
    layout.child(
        panel()
            .key("extension-page-content")
            .grow(1.)
            .min_w(0.)
            .child(header)
            .child(filled(body(&content))),
    )
}
