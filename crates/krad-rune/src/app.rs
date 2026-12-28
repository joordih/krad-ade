mod login_env;
mod notifications;
use crate::{
    features::palette,
    scenes::{
        attention, automations, editor, kraddie, motion, new_chat, notes, review, session,
        settings, variants, SCENES,
    },
    shell as home, ui,
    ui::fps,
};
use rune::{AppSpec, Cx, El, Key, KeyEvent, Tx};
use std::time::Duration;

pub(crate) const WINDOW: (f32, f32) = (1440., 900.);
pub(crate) const FONT_FAMILIES: (&str, &str) = ("Inter", "IBM Plex Mono");
const QUIT_CLEANUP_MARGIN: Duration = Duration::from_secs(1);
pub(crate) const QUIT_CLEANUP_TIMEOUT: Duration = Duration::from_secs(
    crate::runtime::connection::SETTLE_TIMEOUT.as_secs()
        + krad_runtime::STOP_WAIT.as_secs()
        + QUIT_CLEANUP_MARGIN.as_secs(),
);
const QUIT_THREAD: &str = "rune-quit";

pub(crate) fn quit_cleanup(s: &mut State, cleanup: rune::QuitCleanup, _tx: &mut Tx) {
    let programs = s.home.stop_extensions();
    let worker = s.home.bridge.give_up();
    if worker.is_none() && programs.is_empty() {
        cleanup.finish();
        return;
    }
    let _ = std::thread::Builder::new()
        .name(QUIT_THREAD.to_owned())
        .spawn(move || {
            drop(programs);
            if let Some(worker) = worker {
                let _ = worker.join();
            }
            cleanup.finish();
        });
}
const FONTS: &[&[u8]] = &[
    include_bytes!("../../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexMono-Regular.ttf"),
    include_bytes!("../../../assets/fonts/IBMPlexMono-Medium.ttf"),
    include_bytes!("../../../assets/fonts/OpenMono-Regular.ttf"),
    include_bytes!("../../../assets/fonts/OpenMono-Italic.ttf"),
    include_bytes!("../../../assets/fonts/OpenMono-Bold.ttf"),
    include_bytes!("../../../assets/fonts/OpenMono-BoldItalic.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Italic.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Bold.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-BoldItalic.ttf"),
];

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    #[default]
    Session,
    Motion,
    Attention,
    Review,
    Variants,
    Kraddie,
    Automations,
    Editor,
    Notes,
    Settings,
    NewChat,
    Extension,
}
impl Page {
    pub(crate) const fn available(self) -> bool {
        crate::COMPANIONS_ENABLED || !matches!(self, Self::Kraddie | Self::Automations)
    }
}

#[derive(Default)]
pub struct State {
    pub(crate) alerts: Option<notifications::Delivery>,
    pub(crate) gallery: Option<rune::Provided<ui::thumbnail::Gallery>>,
    pub(crate) typography: ui::text_scale::Typography,
    pub(crate) home: home::Model,
    pub(crate) fps: fps::Meter,
    pub(crate) palette: palette::Model,
    pub(crate) preview: bool,
    pub(crate) page: Page,
    pub(crate) settings_origin: Page,
    pub(crate) last_frame: Option<f64>,
    pub(crate) session: session::Model,
    pub(crate) motion: motion::Model,
    pub(crate) attention: attention::Model,
    pub(crate) review: review::Model,
    pub(crate) variants: variants::Model,
    pub(crate) kraddie: kraddie::Model,
    pub(crate) automations: automations::Model,
    pub(crate) editor: editor::Model,
    pub(crate) notes: notes::Model,
    pub(crate) settings: settings::Model,
    pub(crate) new_chat: new_chat::Model,
}
impl State {
    pub(crate) fn navigate(&mut self, page: Page) {
        if self.preview {
            self.open(page);
        } else {
            self.home.navigate(page);
        }
    }
    pub fn open(&mut self, page: Page) {
        self.preview = true;
        if page == Page::Settings && self.page != Page::Settings {
            self.settings_origin = self.page;
        }
        self.page = page;
        self.last_frame = None;
        if page == Page::Attention {
            self.attention.closed = false;
        }
    }
}
pub(crate) fn view(s: &State, cx: &mut Cx<State>) -> El {
    s.typography
        .view(cx, |cx| match &s.gallery {
            Some(gallery) => cx.provide(gallery, |cx| content(s, cx)),
            None => content(s, cx),
        })
        .on_window_focus(|s: &mut State, focused, _| {
            if let Some(alerts) = &mut s.alerts {
                alerts.focused = focused;
            }
        })
}

fn content(s: &State, cx: &mut Cx<State>) -> El {
    if !s.preview {
        cx.zoom(s.home.display.scale());
        let shown = s.home.with_sizes(cx, |cx| {
            s.home.display.view(cx, |cx| home::commands::view(s, cx))
        });
        return home::zoom::watched(shown);
    }
    match s.page {
        Page::Session => session::view(s, cx),
        Page::Motion => motion::view(s, cx),
        Page::Attention => attention::view(s, cx),
        Page::Review => review::view(s, cx),
        Page::Variants => variants::view(s, cx),
        Page::Kraddie => kraddie::view(s, cx),
        Page::Automations => automations::view(s, cx),
        Page::Editor => editor::view(s, cx),
        Page::Notes => notes::view(s, cx),
        Page::Settings => settings::view(s, cx),
        Page::NewChat => new_chat::view(s, cx),
        Page::Extension => rune::el(),
    }
}
pub(crate) fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    if !s.preview {
        let searching = s.palette.wants_notes(tx);
        let changed = s.home.poll_with_search(tx, searching);
        if let Some(path) = s.home.editor.take_mention_choice() {
            home::commands::open_palette(s, tx);
            s.palette.ask(&path);
        }
        let changed = changed
            | s.alerts
                .as_mut()
                .is_some_and(|alerts| alerts.poll(&mut s.home));
        if changed && s.palette.open {
            s.palette.invalidate_sessions();
        }
        let decoded = s.gallery.as_ref().is_some_and(|gallery| gallery.poll());
        return s.fps.poll(tx) | home::commands::poll(s, tx) | decoded | changed;
    }
    let dt = s
        .last_frame
        .replace(now)
        .map_or(0., |last| (now - last).max(0.));
    let changed = match s.page {
        Page::Session => session::tick(s, dt),
        Page::NewChat => new_chat::tick(s, dt),
        _ => return false,
    };
    let delay = if s.page == Page::Session {
        session::next_update(&s.session)
    } else {
        new_chat::next_update(&s.new_chat)
    };
    tx.wake_after(Duration::from_secs_f64(delay));
    changed
}
pub fn on_key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if !s.preview {
        return home::commands::key(s, event, tx);
    }
    if let Key::Function(n @ 1..) = event.key {
        if let Some((_, open)) = SCENES.get(usize::from(n - 1)) {
            open(s);
            return true;
        }
    }
    if event.is_command(',') {
        s.open(Page::Settings);
        return true;
    }
    if event.is_command('k') {
        new_chat::open(s, tx);
        return true;
    }
    if event.is_command('e') {
        s.open(if s.page == Page::Editor {
            Page::Session
        } else {
            Page::Editor
        });
        return true;
    }
    if event.is_command('n') {
        s.open(Page::NewChat);
        return true;
    }
    if s.page == Page::Settings && event.key == Key::Escape {
        s.open(s.settings_origin);
        return true;
    }
    s.page == Page::NewChat && new_chat::on_key(s, event, tx)
}
pub fn run() {
    login_env::adopt();
    rune::ensure_el_hooks();
    let snapshot = std::env::args_os().any(|arg| arg == "--snap");
    let native_controls = !snapshot || std::env::args_os().any(|arg| arg == "--chrome");
    #[cfg(debug_assertions)]
    let context_snapshot = snapshot
        && std::env::args_os()
            .zip(std::env::args_os().skip(1))
            .any(|(arg, value)| {
                arg == "--scene"
                    && crate::scenes::snapshots::SCENES
                        .iter()
                        .any(|(name, _)| value == *name)
            });
    #[cfg(not(debug_assertions))]
    let context_snapshot = false;
    let scenes = SCENES;
    #[cfg(debug_assertions)]
    let scenes = if context_snapshot {
        crate::scenes::snapshots::SCENES
    } else {
        scenes
    };
    let app = rune::App::new(AppSpec {
        fonts: FONTS,
        families: FONT_FAMILIES,
        setup: Some(|s: &mut State, wake| {
            s.gallery = Some(rune::Provided::new(ui::thumbnail::Gallery::new(
                wake.clone(),
            )));
            if !std::env::args_os().any(|arg| arg == "--snap" || arg == "--scene") {
                if !s.preview && !std::env::args_os().any(|arg| arg == "--window-script") {
                    s.alerts = Some(notifications::Delivery::new(wake.clone()));
                }
                s.home.remember_side_panel();
                s.home.remember_folds();
                s.home.bridge.enable(wake);
            }
        }),
        poll: (!context_snapshot).then_some(poll),
        on_key: Some(on_key),
        scenes,
        ..AppSpec::new("Krad · Rune", WINDOW, State::default, view)
    })
    .on_frame_drawn(|rt| rt.state.fps.drawn())
    .on_ime(crate::features::artifacts::compose)
    .on_quit_cleanup(QUIT_CLEANUP_TIMEOUT, quit_cleanup)
    .font_smoothing(rune::FontSmoothing::Windfoil)
    .chrome(rune::Chrome {
        full_size_content: native_controls,
        traffic_lights: native_controls.then_some((12., (ui::BAR_HEIGHT - 14.) / 2.)),
        ..Default::default()
    });
    match ui::titlebar().filter(|_| native_controls) {
        Some(titlebar) => app.titlebar(titlebar),
        None => app,
    }
    .run();
}
