use super::{copy_control, factor, CopyLook, Model, ReplyId};
use crate::ui::markdown::{body, Arrival, Copied, Look};
use crate::ui::tokens::FG;
use rune::El;
use std::hash::{DefaultHasher, Hash, Hasher};

const TEXT_SIZE: f32 = 14.;
const TEXT_LEADING: f32 = 21.;
const CODE_SIZE: f32 = 13.;

#[derive(Clone, Copy, Debug, Hash)]
pub(crate) struct Place {
    pub(crate) scope: u64,
    pub(crate) message: usize,
    pub(crate) part: usize,
}

impl Place {
    pub(crate) const fn main((message, part): (usize, usize)) -> Self {
        Self {
            scope: 0,
            message,
            part,
        }
    }

    fn block(self, key: &str) -> ReplyId {
        let mut hash = DefaultHasher::new();
        (self, key).hash(&mut hash);
        ReplyId::Block(hash.finish())
    }
}

pub(super) const fn arrival(is_live: bool, is_last: bool) -> Arrival {
    match (is_live, is_last) {
        (false, _) => Arrival::Settled,
        (true, false) => Arrival::Closed,
        (true, true) => Arrival::Open,
    }
}

pub(crate) fn assistant_text(model: &Model, text: &str, place: Place, arrival: Arrival) -> El {
    let copy = |copied, key: &str, source: String| {
        let label = match copied {
            Copied::Code => "Copy code",
            Copied::Table => "Copy table",
        };
        copy_control(model, place.block(key), CopyLook::small(label), move |tx| {
            tx.copy(&source);
        })
    };
    body(
        text,
        &Look {
            key: format!("{}-{}", place.message, place.part),
            size: TEXT_SIZE,
            leading: TEXT_LEADING,
            code_size: CODE_SIZE,
            scale: factor(),
            ink: FG,
            arrival,
            decorate: super::references::decorate_inline,
            copy: Some(&copy),
        },
    )
}
