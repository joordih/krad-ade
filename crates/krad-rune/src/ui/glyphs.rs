use crate::ui::tokens::ink;
use krad_domain::IconSet;
use rune::{canvas, icon, El, Icon, LineCap, Shape};

const STROKE: f32 = 1.2;

macro_rules! drawing {
    ($library:literal, $file:literal) => {
        Icon::svg(
            concat!($library, "-", $file),
            include_str!(concat!(
                "../../../../assets/icons/libraries/",
                $library,
                "/",
                $file,
                ".svg"
            )),
        )
    };
}

macro_rules! glyphs {
    ($($glyph:ident => $file:literal,)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Glyph {
            $($glyph),+
        }

        #[cfg(test)]
        const ALL: &[Glyph] = &[$(Glyph::$glyph),+];
        const COUNT: usize = [$($file),+].len();
        static LUCIDE: [Icon; COUNT] = [$(drawing!("lucide", $file)),+];
        static PHOSPHOR: [Icon; COUNT] = [$(drawing!("phosphor", $file)),+];
        static TABLER: [Icon; COUNT] = [$(drawing!("tabler", $file)),+];
        static FLUENT: [Icon; COUNT] = [$(drawing!("fluent", $file)),+];
        static REMIX: [Icon; COUNT] = [$(drawing!("remix", $file)),+];
        static CODICONS: [Icon; COUNT] = [$(drawing!("codicons", $file)),+];
        static HUGEICONS: [Icon; COUNT] = [$(drawing!("hugeicons", $file)),+];

        const fn library(set: IconSet) -> Option<&'static [Icon; COUNT]> {
            Some(match set {
                IconSet::Krad => return None,
                IconSet::Lucide => &LUCIDE,
                IconSet::Phosphor => &PHOSPHOR,
                IconSet::Tabler => &TABLER,
                IconSet::Fluent => &FLUENT,
                IconSet::Remix => &REMIX,
                IconSet::Codicons => &CODICONS,
                IconSet::Hugeicons => &HUGEICONS,
            })
        }
    };
}

glyphs! {
    Add => "add",
    Agent => "agent",
    ArrowDown => "arrow-down",
    ArrowLeft => "arrow-left",
    ArrowUp => "arrow-up",
    Automation => "automation",
    Bell => "bell",
    Bot => "bot",
    Box => "box",
    Branch => "branch",
    Chart => "chart",
    Chat => "chat",
    Check => "check",
    ChevronDown => "chevron-down",
    ChevronLeft => "chevron-left",
    ChevronRight => "chevron-right",
    ChevronUp => "chevron-up",
    Clock => "clock",
    Close => "close",
    Code => "code",
    Collapse => "collapse",
    Command => "command",
    Context => "context",
    Copy => "copy",
    Diff => "diff",
    Download => "download",
    Edit => "edit",
    Expand => "expand",
    External => "external",
    File => "file",
    Folder => "folder",
    FolderAdd => "folder-add",
    Fork => "fork",
    Graph => "graph",
    Grid => "grid",
    Home => "home",
    Image => "image",
    Issue => "issue",
    Layers => "layers",
    List => "list",
    Menu => "menu",
    Mic => "mic",
    Monitor => "monitor",
    More => "more",
    NewSession => "new-session",
    Note => "note",
    Panel => "panel",
    Plan => "plan",
    Plug => "plug",
    Pulse => "pulse",
    Quote => "quote",
    Refresh => "refresh",
    Remove => "remove",
    Review => "review",
    Search => "search",
    Server => "server",
    Settings => "settings",
    Shield => "shield",
    Slash => "slash",
    Sliders => "sliders",
    Sort => "sort",
    Sparkle => "sparkle",
    Split => "split",
    Stop => "stop",
    Template => "template",
    Terminal => "terminal",
    Tree => "tree",
    Variants => "variants",
    Views => "views",
    Warning => "warning",
}

impl Glyph {
    pub(crate) fn drawn(self, set: IconSet) -> Option<&'static Icon> {
        library(set)?.get(self as usize)
    }

    pub(crate) fn or(self, own: &'static Icon) -> &'static Icon {
        self.drawn(super::theme::icon_set()).unwrap_or(own)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mark {
    glyph: Glyph,
    own: &'static str,
}

impl Mark {
    pub(crate) const fn new(glyph: Glyph, own: &'static str) -> Self {
        Self { glyph, own }
    }

    pub(crate) fn view(self, grid: f32, size: f32, color: u32) -> El {
        self.view_capped(grid, size, color, LineCap::Round)
    }

    pub(crate) fn view_capped(self, grid: f32, size: f32, color: u32, cap: LineCap) -> El {
        self.glyph.drawn(super::theme::icon_set()).map_or_else(
            || self.stroked(grid, size, color, cap),
            |shape| icon(shape, size).color(ink(color)),
        )
    }

    pub(crate) fn view_from(self, set: IconSet, size: f32, color: u32) -> El {
        self.glyph.drawn(set).map_or_else(
            || self.stroked(size, size, color, LineCap::Round),
            |shape| icon(shape, size).color(ink(color)),
        )
    }

    fn stroked(self, grid: f32, size: f32, color: u32, cap: LineCap) -> El {
        canvas(
            Shape::new()
                .view_box(grid, grid)
                .stroke_svg(self.own, STROKE, cap, ink(color)),
        )
        .size(size, size)
    }
}

#[cfg(test)]
mod tests {
    use super::{library, ALL, COUNT};
    use krad_domain::IconSet;

    #[test]
    fn every_library_draws_every_icon() {
        assert_eq!(ALL.len(), COUNT);
        for set in IconSet::ALL {
            let drawings = library(set);
            assert_eq!(drawings.is_none(), set == IconSet::Krad);
            for (glyph, shape) in ALL.iter().zip(drawings.into_iter().flatten()) {
                assert!(shape.view_box().is_some(), "{set:?} {glyph:?}");
                assert!(shape.body.contains("currentColor"), "{set:?} {glyph:?}");
                assert_eq!(
                    glyph.drawn(set).map(|drawn| drawn.name),
                    Some(shape.name),
                    "{set:?} {glyph:?}"
                );
            }
        }
    }
}
