use super::{col, el, El, Model, State};

pub(super) fn rows(
    key: &'static str,
    count: usize,
    height: f32,
    render: fn(&Model, usize) -> Option<El>,
) -> El {
    col()
        .key(key)
        .w_full()
        .growth(rune::GrowthSpec::default())
        .virtual_rows_version(count)
        .virtual_rows(
            count,
            height,
            move |_: &State, i| format!("{key}-{i}").into(),
            move |s: &State, i| {
                s.home
                    .notes()
                    .and_then(|model| render(model, i))
                    .map_or_else(el, |item| col().w_full().child(item))
            },
        )
}
