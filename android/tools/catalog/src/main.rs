use krad_domain::Theme;
use krad_palette::{krad_palette, theme_library, themed, Palette};
use serde_json::{json, Map, Value};
use std::error::Error;
use std::io::Write as _;

const VERSION: u32 = 1;

fn hex(color: u32) -> String {
    format!("#{color:06x}")
}

fn painted(palette: &Palette) -> Value {
    json!({
        "backdrop": hex(palette.backdrop_from),
        "backdrop_end": hex(palette.backdrop_to),
        "text_strong": hex(palette.text_strong),
        "text": hex(palette.text_default),
        "text_subtle": hex(palette.text_subtle),
        "text_muted": hex(palette.text_muted),
        "text_disabled": hex(palette.text_disabled),
        "surface": hex(palette.bg_surface),
        "selected_row": hex(palette.bg_row_selected),
        "panel": hex(palette.bg_panel),
        "chip": hex(palette.chip_bg),
        "chip_text": hex(palette.chip_fg),
        "accent": hex(palette.accent),
        "accent_pressed": hex(palette.accent_pressed),
        "on_accent": hex(palette.on_accent),
        "attention": hex(palette.attention_text),
        "success": hex(palette.success_fg),
        "warning": hex(palette.warning_fg),
        "error": hex(palette.error_fg),
        "info": hex(palette.info_fg),
        "keyword": hex(palette.syntax.keyword),
        "string": hex(palette.syntax.string),
        "comment": hex(palette.syntax.comment),
        "number": hex(palette.syntax.number),
        "type": hex(palette.syntax.type_name),
    })
}

fn palettes(themes: &[Theme]) -> Map<String, Value> {
    themes
        .iter()
        .map(|theme| {
            let palette = krad_palette(&theme.id).map_or_else(|| painted(&themed(theme)), painted);
            (theme.id.0.clone(), palette)
        })
        .collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let themes = theme_library(Vec::new());
    let catalog = json!({
        "version": VERSION,
        "palettes": palettes(&themes),
        "themes": themes,
    });
    let mut out = std::io::stdout().lock();
    serde_json::to_writer_pretty(&mut out, &catalog)?;
    writeln!(out)?;
    Ok(())
}
