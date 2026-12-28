use crate::ui::{glyphs::Glyph, theme::icon_set};
use krad_extensions::api::Icon as Named;
use rune::Icon;

macro_rules! icons {
    ($($name:ident => $file:literal $(, $glyph:ident)?;)+) => {
        #[cfg(test)]
        const ALL: &[Named] = &[$(Named::$name),+];

        fn own(icon: Named) -> &'static Icon {
            match icon {
                $(Named::$name => {
                    static SHAPE: Icon = Icon::svg(
                        concat!("extension-", $file),
                        include_str!(concat!("../../../../../assets/icons/", $file, ".svg")),
                    );
                    &SHAPE
                })+
            }
        }

        fn glyph(icon: Named) -> Option<Glyph> {
            match icon {
                $($(Named::$name => Some(Glyph::$glyph),)?)+
                _ => None,
            }
        }
    };
}

icons! {
    Add => "add-01", Add;
    Attach => "attachment-01";
    Bell => "notification-01", Bell;
    Book => "book-open-01";
    Cancel => "cancel-circle";
    Check => "checkmark-circle-02", Check;
    ChevronDown => "arrow-down-01", ChevronDown;
    ChevronLeft => "arrow-left-01", ChevronLeft;
    ChevronRight => "arrow-right-01", ChevronRight;
    ChevronUp => "arrow-up-01", ChevronUp;
    Close => "cancel-01", Close;
    Copy => "copy-01", Copy;
    Exchange => "exchange-01";
    Expand => "arrow-expand-01", Expand;
    File => "file-01", File;
    Flag => "flag-02";
    Flash => "flash";
    Flow => "flow-connection";
    Folder => "folder-01", Folder;
    GitBranch => "git-branch", Branch;
    Key => "key-01";
    Layers => "layers-01", Layers;
    ListView => "list-view", List;
    Loading => "loading-03";
    Lock => "square-lock-02";
    Magic => "ai-magic", Sparkle;
    Minus => "minus-sign";
    More => "more-horizontal", More;
    Note => "note-01", Note;
    OpenExternal => "square-arrow-up-right", External;
    Pencil => "pencil-edit-01", Edit;
    Play => "play-circle";
    Plug => "plug-socket", Plug;
    Refresh => "refresh", Refresh;
    Repeat => "repeat";
    Search => "search-01", Search;
    Settings => "settings-02", Settings;
    Stop => "stop-circle", Stop;
    Target => "target-02";
    Tasks => "task-done-01";
    Terminal => "computer-terminal-01", Terminal;
    TreeView => "tree-view", Tree;
    Undo => "arrow-turn-backward";
    Workflow => "workflow-square-10";
}

pub(crate) fn shape(icon: Named) -> &'static Icon {
    glyph(icon)
        .and_then(|glyph| glyph.drawn(icon_set()))
        .unwrap_or_else(|| own(icon))
}

#[cfg(test)]
mod tests {
    use super::{own, ALL};

    #[test]
    fn every_extension_icon_has_a_drawing_that_takes_the_text_colour() {
        for icon in ALL {
            let shape = own(*icon);
            assert!(shape.view_box().is_some(), "{icon:?}");
            assert!(shape.body.contains("currentColor"), "{icon:?}");
        }
    }
}
