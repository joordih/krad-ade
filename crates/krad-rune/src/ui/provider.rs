use crate::{
    ui::theme::color,
    ui::thumbnail,
    ui::tokens::{label, DIM},
};
use rune::{el, icon, El, Icon, Image, SurfaceFit};

const SIZE: f32 = 16.;
static CLAUDE: Icon = Icon::svg(
    "provider-claude",
    include_str!("../../../../assets/icons/brand-claude.svg"),
);
static OPENAI: Icon = Icon::svg(
    "provider-openai",
    include_str!("../../../../assets/icons/brand-openai.svg"),
);
static GEMINI: Icon = Icon::svg(
    "provider-gemini",
    include_str!("../../../../assets/icons/brand-gemini.svg"),
);
static OPENCODE: Icon = Icon::svg(
    "provider-opencode",
    include_str!("../../../../assets/icons/brand-opencode.svg"),
);
static ANTIGRAVITY: Icon = Icon::svg(
    "provider-antigravity",
    include_str!("../../../../assets/icons/brand-antigravity.svg"),
);
static COMMAND: Icon = Icon::svg(
    "provider-command",
    include_str!("../../../../assets/icons/brand-command-code.svg"),
);

fn brand(name: &str) -> Option<(&'static Icon, u32)> {
    match name.trim().to_ascii_lowercase().as_str() {
        "anthropic" | "claude code" | "claude" => Some((&CLAUDE, 0xde_835f)),
        "openai" | "openai codex" | "openai-codex" | "chatgpt" | "codex" => {
            Some((&OPENAI, super::INK))
        }
        "gemini" | "google" | "gemini cli" | "google gemini" => Some((&GEMINI, 0x75_b9fb)),
        "opencode" | "opencode zen" => Some((&OPENCODE, super::INK)),
        "antigravity" => Some((&ANTIGRAVITY, 0x31_86ff)),
        "command code" | "command-code" => Some((&COMMAND, super::INK)),
        _ => None,
    }
}

fn full_color(shape: &'static Icon) -> Option<Image> {
    std::ptr::eq(shape, &raw const ANTIGRAVITY)
        .then(|| thumbnail::antigravity(SIZE))
        .flatten()
        .filter(Image::is_ready)
}

pub(crate) fn mark(name: &str) -> El {
    let image = match brand(name) {
        Some((shape, tint)) => match full_color(shape) {
            Some(image) => el()
                .size(SIZE, SIZE)
                .pixels_fit(image.pixels(), SurfaceFit::Fit),
            None => icon(shape, SIZE).color(color(tint)),
        },
        None => label(
            name.chars()
                .next()
                .unwrap_or('·')
                .to_ascii_uppercase()
                .to_string(),
            12.,
            DIM,
        ),
    };
    el().size(SIZE, SIZE)
        .center()
        .role("img")
        .label(name.to_owned())
        .help(name.to_owned())
        .child(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_aliases_share_their_brand() {
        for (alias, expected) in [
            ("Anthropic", &CLAUDE),
            ("Claude Code", &CLAUDE),
            ("OpenAI", &OPENAI),
            ("ChatGPT", &OPENAI),
            ("Google", &GEMINI),
            ("opencode", &OPENCODE),
            ("Antigravity", &ANTIGRAVITY),
        ] {
            assert!(brand(alias).is_some_and(|(shape, _)| std::ptr::eq(shape, expected)));
        }
        assert!(brand("local").is_none());
    }
}
