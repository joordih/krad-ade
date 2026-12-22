use super::{color, label, ui, Tab, SECONDARY};
pub(crate) use crate::ui::charts::{fraction, ring};
use crate::ui::theme::wash;
use krad_domain::Spend;
use rune::{col, el, row, spacer, El};
const MINT: u32 = 0x70_d5ae;
const SKY: u32 = 0x75_b9fb;
const LILAC: u32 = 0xb3_99ed;
const SAND: u32 = 0xed_b775;
const COLORS: [u32; 4] = [MINT, SKY, LILAC, SAND];

pub(super) fn capacity(left: u16, tint: u32) -> El {
    el().size(64., 64.)
        .center()
        .child(ring(&[(f32::from(left) / 100., tint)], 64.).absolute(0., 0.))
        .child(crate::ui::tokens::mono(format!("{left}%"), 14., ui::INK))
}

fn amount(spend: Spend, tab: Tab) -> u64 {
    if tab == Tab::Cost {
        spend.cost.nanos()
    } else {
        spend.tokens.total()
    }
}

pub(super) fn value(spend: Spend, tab: Tab) -> String {
    match tab {
        Tab::Tokens => spend.tokens.total().to_string(),
        _ if spend.cost.is_zero() => "No recorded cost".into(),
        _ => spend.cost.to_string(),
    }
}

pub(super) fn comparison(spend: Spend, total: Spend, tab: Tab, width: f32) -> El {
    let share = fraction(amount(spend, tab), amount(total, tab));
    let tint = if tab == Tab::Tokens { SKY } else { MINT };
    el().size(width, 7.)
        .radius(3.5)
        .fill(wash().alpha(0.07))
        .child(el().size(width * share, 7.).radius(3.5).fill(color(tint)))
}

pub(crate) fn breakdown(spend: Spend) -> El {
    let tokens = spend.tokens;
    let values = [
        tokens.input,
        tokens.output,
        tokens.cache_read,
        tokens.cache_write,
    ];
    let parts =
        std::array::from_fn::<_, 4, _>(|i| (fraction(values[i], tokens.total()), COLORS[i]));
    let mut legend = col().gap(7.).grow(1.);
    for ((name, count), tint) in ["Input", "Output", "Cache read", "Cache write"]
        .into_iter()
        .zip(values)
        .zip(COLORS)
    {
        legend = legend.child(
            row()
                .items_center()
                .gap(7.)
                .child(el().size(7., 7.).radius(3.5).fill(color(tint)))
                .child(label(name, SECONDARY))
                .child(spacer())
                .child(crate::ui::tokens::mono(count.to_string(), 12., ui::INK)),
        );
    }
    row()
        .key("token-breakdown")
        .role("group")
        .label(format!(
            "Input {} · Output {} · Cache read {} · Cache write {}",
            tokens.input, tokens.output, tokens.cache_read, tokens.cache_write
        ))
        .items_center()
        .gap(18.)
        .child(ring(&parts, 100.))
        .child(legend)
}

#[cfg(test)]
mod tests {
    #[test]
    fn proportions_are_bounded_for_empty_and_saturated_counts() {
        for (value, total, expected) in [
            (0, 0, 0.),
            (1, 4, 0.25),
            (u64::MAX, u64::MAX, 1.),
            (42, 1, 1.),
        ] {
            assert!((super::fraction(value, total) - expected).abs() < f32::EPSILON);
        }
    }
}
