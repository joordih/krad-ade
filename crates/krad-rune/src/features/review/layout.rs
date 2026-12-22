use super::{Model, GAP};
use crate::{
    ui::{
        split::{divider, Axis},
        widgets::{hair, label, SUB},
    },
    State,
};
use rune::{col, row, El, ScrollSpec};

const MIN_LIST: f32 = 240.;
const MIN_DETAIL: f32 = 600.;
const MIN_FILES: f32 = 168.;
const MIN_DIFF: f32 = 508.;
const HANDLE: f32 = 8.;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub(super) list: f32,
    list_max: f32,
    files: f32,
    files_max: f32,
}

impl Layout {
    pub(super) fn new(model: &Model, width: f32) -> Self {
        let list_max = (width - HANDLE - MIN_DETAIL).min(460.);
        let (list, detail) = if list_max <= MIN_LIST {
            (width, width)
        } else {
            let list = model.list_size.value(280., MIN_LIST, list_max);
            (list, width - list - HANDLE)
        };
        let files_max = (detail - HANDLE - MIN_DIFF).min(420.);
        let files = model
            .file_size
            .value(240., MIN_FILES, files_max.max(MIN_FILES));
        Self {
            list,
            list_max,
            files,
            files_max,
        }
    }

    pub(super) fn panels(self, model: &Model, list: impl FnOnce() -> El, main: El) -> El {
        if self.list_max <= MIN_LIST {
            let text = if model.show_requests {
                "‹ Back to review"
            } else {
                "‹ Reviews"
            };
            let toggle = row()
                .key("review-switch-pane")
                .h(30.)
                .center_y()
                .px(10.)
                .radius(6.)
                .hover_fill(hair())
                .role("button")
                .label(text)
                .focusable(true)
                .child(label(text, 13., SUB))
                .on_press(|s: &mut State| {
                    s.home.review.show_requests = !s.home.review.show_requests;
                });
            return col()
                .grow(1.)
                .min_w(0.)
                .gap(4.)
                .child(row().child(toggle))
                .child(if model.show_requests {
                    list().grow(1.).min_h(0.).key("review-requests")
                } else {
                    main.min_h(0.).key("review-detail")
                });
        }
        row()
            .grow(1.)
            .min_w(0.)
            .child(list().key("review-requests"))
            .child(divider(
                "Resize review list",
                Axis::Left,
                self.list,
                MIN_LIST,
                self.list_max,
                |s| &mut s.home.review.list_size,
            ))
            .child(main.key("review-detail"))
    }

    pub(super) fn file_list(self) -> El {
        let list = if self.files_max <= MIN_FILES {
            row().h(42.).center_y().scroll_x()
        } else {
            col().w(self.files).py(10.).scroll(ScrollSpec::default())
        };
        list.key("review-files").px(8.).gap(GAP)
    }

    pub(super) fn file(self, item: El) -> El {
        if self.files_max <= MIN_FILES {
            item.w(182.)
        } else {
            item
        }
    }

    pub(super) fn diff(self, files: El, body: El) -> El {
        let layout = if self.files_max <= MIN_FILES {
            col().child(files)
        } else {
            row().child(files).child(divider(
                "Resize review files",
                Axis::Left,
                self.files,
                MIN_FILES,
                self.files_max,
                |s| &mut s.home.review.file_size,
            ))
        };
        layout.grow(1.).min_h(0.).min_w(0.).child(body)
    }
}

#[cfg(test)]
#[path = "../../../tests/flows/review_layout.rs"]
mod tests;
