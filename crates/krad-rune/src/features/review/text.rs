use crate::ui::{
    markdown::{self, with_links, Arrival, Look},
    widgets::{heading, label, BODY, MUTED},
};
use krad_domain::review::{Note, User};
use rune::{col, El};

const CODE_SIZE: f32 = 13.;
const LEADING: f32 = 22.;

pub(super) fn author_label(user: &User) -> &str {
    if user.name.is_empty() {
        &user.username
    } else {
        &user.name
    }
}

pub(super) fn reply(note: &Note, size: f32) -> El {
    col()
        .gap(4.)
        .min_w(0.)
        .child(heading(author_label(&note.author), size).truncate())
        .child(body(&note.body, size, MUTED))
}

pub(crate) fn description(raw: &str) -> El {
    if raw.trim().is_empty() {
        return label("No description provided.", 14., MUTED);
    }
    body(raw.trim(), 14., BODY)
}

pub(super) fn body(raw: &str, size: f32, ink: u32) -> El {
    markdown::body(
        raw,
        &Look {
            key: "note".to_owned(),
            size,
            leading: LEADING,
            code_size: CODE_SIZE.min(size),
            scale: 1.,
            ink,
            arrival: Arrival::Settled,
            decorate: with_links,
            copy: None,
        },
    )
}
