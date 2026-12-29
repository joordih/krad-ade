use super::{picture, view::PAGE};
use krad_artifacts::{
    program_in, served_file,
    wire::{Area, EngineMsg, HostMsg, Layer, PageCursor, Sight, TabId, Viewport},
    Engine, Frame, Heard,
};
use krad_domain::{ArtifactContent, ArtifactFiles, ARTIFACT_ENTRY};
use rune::{NativeSurface, Tx, Waker};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TryRecvError},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

const PROGRAM_VARIABLE: &str = "KRAD_ARTIFACT_ENGINE";
const ENGINE_FOLDER: &str = "artifact-engine";
const STARTER: &str = "krad-artifacts-starter";
const UNUSED_LIMIT: Duration = Duration::from_mins(5);
const NOT_INSTALLED: &str = "The artifact engine is not installed on this computer.";
const STOPPED: &str = "The artifact engine stopped.";
const FIRST_CARET: Area = Area {
    x: 0.,
    y: 0.,
    width: 0.,
    height: 16.,
};

pub(super) enum News {
    Heard(EngineMsg),
    Painted(TabId),
    Stopped,
}

#[derive(Default)]
enum Power {
    #[default]
    Off,
    Starting(Receiver<Result<Engine, String>>, Receiver<News>),
    On(Engine, Receiver<News>),
    Failed(String),
}

#[derive(Default)]
struct Stage {
    page: NativeSurface,
    popup: NativeSurface,
    tab: TabId,
    painted: AtomicBool,
}

impl Stage {
    fn paint(&self, frame: &Frame) -> Option<TabId> {
        if self.tab != frame.tab {
            return None;
        }
        let surface = match frame.layer {
            Layer::Page => &self.page,
            Layer::Popup => &self.popup,
        };
        if let Err(error) = picture::paint(frame, surface) {
            tracing::debug!(%error, "an artifact frame was not painted");
            return None;
        }
        let is_first = frame.layer == Layer::Page && !self.painted.swap(true, Ordering::AcqRel);
        is_first.then_some(frame.tab)
    }
}

struct Page {
    tab: TabId,
    files: ArtifactFiles,
    is_open: bool,
    is_painted: bool,
    sight: Sight,
    cursor: PageCursor,
    caret: Area,
    popup: Option<Area>,
    problem: Option<String>,
}

#[derive(Default)]
pub(crate) struct Painter {
    power: Power,
    stage: Arc<Stage>,
    target: Target,
    page: Option<Page>,
    last_tab: u64,
    viewport: Viewport,
    unused_since: Option<Instant>,
    has_keyboard: bool,
}

fn program() -> Option<PathBuf> {
    std::env::var_os(PROGRAM_VARIABLE)
        .map(PathBuf::from)
        .or_else(|| Some(program_in(&krad_store::config_dir()?.join(ENGINE_FOLDER))))
        .filter(|program| program.is_file())
}

type Target = Arc<Mutex<Arc<Stage>>>;

fn listener(
    target: Target,
    news: Sender<News>,
    wake: Option<Waker>,
) -> impl Fn(Heard) + Send + Sync + 'static {
    move |heard| {
        let told = match heard {
            Heard::Message(EngineMsg::Console { .. } | EngineMsg::Blocked { .. }) => {
                tracing::trace!("an artifact wrote to its console or was held back");
                return;
            }
            Heard::Message(message) => Some(News::Heard(message)),
            Heard::Frame(frame) => {
                let stage = target
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clone();
                stage.paint(&frame).map(News::Painted)
            }
            Heard::Stopped => Some(News::Stopped),
        };
        if told.is_some_and(|told| news.send(told).is_err()) {
            return;
        }
        if let Some(wake) = &wake {
            wake();
        }
    }
}

impl Power {
    fn start(program: PathBuf, target: Target, wake: Option<Waker>) -> Self {
        let (send_news, news) = mpsc::channel();
        let (send_engine, engine) = mpsc::channel();
        let hear = listener(target, send_news, wake.clone());
        let started = std::thread::Builder::new()
            .name(STARTER.to_owned())
            .spawn(move || {
                let engine = Engine::start(&program, hear).map_err(|error| error.to_string());
                if send_engine.send(engine).is_ok() {
                    if let Some(wake) = &wake {
                        wake();
                    }
                }
            });
        match started {
            Ok(_) => Self::Starting(engine, news),
            Err(error) => Self::Failed(error.to_string()),
        }
    }

    fn settle(&mut self) -> bool {
        let Self::Starting(engine, _) = self else {
            return false;
        };
        let engine = match engine.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err(STOPPED.to_owned()),
            Ok(engine) => engine,
        };
        let before = std::mem::take(self);
        *self = match (engine, before) {
            (Ok(engine), Self::Starting(_, news)) => Self::On(engine, news),
            (Err(problem), _) => Self::Failed(problem),
            (Ok(_), _) => Self::Off,
        };
        true
    }

    fn news(&self) -> Vec<News> {
        match self {
            Self::On(_, news) => news.try_iter().collect(),
            Self::Off | Self::Starting(..) | Self::Failed(_) => Vec::new(),
        }
    }
}

impl Painter {
    pub(super) fn show(&mut self, content: ArtifactContent) {
        self.close_page();
        self.last_tab += 1;
        let tab = TabId(self.last_tab);
        self.new_stage(tab);
        self.page = Some(Page {
            tab,
            files: content.files,
            is_open: false,
            is_painted: false,
            sight: Sight::Shown,
            cursor: PageCursor::default(),
            caret: FIRST_CARET,
            popup: None,
            problem: None,
        });
    }

    fn new_stage(&mut self, tab: TabId) {
        self.stage = Arc::new(Stage {
            tab,
            ..Stage::default()
        });
        *self
            .target
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Arc::clone(&self.stage);
    }

    fn close_page(&mut self) {
        if let Some(page) = self.page.take().filter(|page| page.is_open) {
            self.send(HostMsg::Close { tab: page.tab });
        }
    }

    pub(super) fn clear(&mut self) {
        self.close_page();
        self.new_stage(TabId::default());
    }

    pub(super) fn retry(&mut self) {
        if matches!(self.power, Power::Failed(_)) {
            self.power = Power::Off;
        }
    }

    fn send(&self, message: HostMsg) {
        if let Power::On(engine, _) = &self.power {
            if let Err(error) = engine.send(message) {
                tracing::debug!(%error, "a message did not reach the artifact engine");
            }
        }
    }

    pub(super) fn tell(&self, message: impl FnOnce(TabId) -> HostMsg) {
        if let Some(page) = self.page.as_ref().filter(|page| page.is_open) {
            self.send(message(page.tab));
        }
    }

    pub(super) fn place(&mut self, viewport: Viewport) {
        let is_empty = viewport.width < 1. || viewport.height < 1.;
        if is_empty || self.viewport == viewport {
            return;
        }
        self.viewport = viewport;
        self.tell(|tab| HostMsg::Resize { tab, viewport });
    }

    pub(crate) fn poll(&mut self, is_visible: bool, wake: Option<Waker>, tx: &mut Tx) -> bool {
        let has_keyboard = is_visible && tx.focused() == Some(PAGE);
        let mut changed = self.power.settle() || self.has_keyboard != has_keyboard;
        self.has_keyboard = has_keyboard;
        for news in self.power.news() {
            changed |= self.hear(news);
        }
        if is_visible {
            self.unused_since = None;
            changed | self.present(wake)
        } else {
            self.rest(tx);
            changed
        }
    }

    fn present(&mut self, wake: Option<Waker>) -> bool {
        let Some(page) = &mut self.page else {
            return false;
        };
        match &self.power {
            Power::Off => {
                self.power = match program() {
                    Some(program) => Power::start(program, Arc::clone(&self.target), wake),
                    None => Power::Failed(NOT_INSTALLED.to_owned()),
                };
                return true;
            }
            Power::Starting(..) | Power::Failed(_) => return false,
            Power::On(..) => {}
        }
        let tab = page.tab;
        if !page.is_open {
            if self.viewport == Viewport::default() {
                return false;
            }
            page.is_open = true;
            page.sight = Sight::Shown;
            let viewport = self.viewport;
            self.send(HostMsg::Open {
                tab,
                viewport,
                entry: ARTIFACT_ENTRY.to_owned(),
            });
        } else if page.sight == Sight::Hidden {
            page.sight = Sight::Shown;
            self.send(HostMsg::Show {
                tab,
                sight: Sight::Shown,
            });
        }
        false
    }

    fn rest(&mut self, tx: &mut Tx) {
        if !matches!(self.power, Power::On(..)) {
            return;
        }
        if let Some(page) = &mut self.page {
            if page.is_open && page.sight == Sight::Shown {
                page.sight = Sight::Hidden;
                let tab = page.tab;
                self.send(HostMsg::Show {
                    tab,
                    sight: Sight::Hidden,
                });
            }
        }
        let unused = self.unused_since.get_or_insert_with(Instant::now).elapsed();
        match UNUSED_LIMIT.checked_sub(unused) {
            Some(left) if !left.is_zero() => tx.wake_after(left),
            _ => {
                self.power = Power::Off;
                self.forget_painting();
            }
        }
    }

    fn forget_painting(&mut self) {
        self.target = Target::default();
        self.new_stage(self.stage.tab);
        if let Some(page) = &mut self.page {
            page.is_open = false;
            page.is_painted = false;
            page.popup = None;
            page.caret = FIRST_CARET;
        }
    }

    fn hear(&mut self, news: News) -> bool {
        match news {
            News::Stopped => {
                self.power = Power::Failed(STOPPED.to_owned());
                self.forget_painting();
                true
            }
            News::Painted(tab) => self.change(tab, |page| page.is_painted = true),
            News::Heard(message) => self.answer(message),
        }
    }

    fn change(&mut self, tab: TabId, change: impl FnOnce(&mut Page)) -> bool {
        let page = self.page.as_mut().filter(|page| page.tab == tab);
        page.map(change).is_some()
    }

    fn answer(&mut self, message: EngineMsg) -> bool {
        match message {
            EngineMsg::Fetch { request, tab, path } => {
                let page = self.page.as_ref().filter(|page| page.tab == tab);
                let file = page.and_then(|page| served_file(&page.files, &path));
                self.send(HostMsg::File { request, file });
                false
            }
            EngineMsg::Failed { tab, reason } => {
                self.change(tab, |page| page.problem = Some(reason))
            }
            EngineMsg::Cursor { tab, cursor } => self.change(tab, |page| page.cursor = cursor),
            EngineMsg::Caret { tab, at } => self.change(tab, |page| page.caret = at),
            EngineMsg::Popup { tab, area } => {
                let changed = self.change(tab, |page| page.popup = area);
                if changed && area.is_none() {
                    self.stage.popup.clear();
                }
                changed
            }
            EngineMsg::Console { .. }
            | EngineMsg::Blocked { .. }
            | EngineMsg::Ready { .. }
            | EngineMsg::Loaded { .. }
            | EngineMsg::Closed { .. } => false,
        }
    }

    pub(super) fn problem(&self) -> Option<&str> {
        match &self.power {
            Power::Failed(problem) => Some(problem),
            Power::Off | Power::Starting(..) | Power::On(..) => {
                self.page.as_ref()?.problem.as_deref()
            }
        }
    }

    pub(super) fn is_painted(&self) -> bool {
        self.page.as_ref().is_some_and(|page| page.is_painted)
    }

    pub(super) fn cursor(&self) -> PageCursor {
        self.page
            .as_ref()
            .map_or_else(PageCursor::default, |page| page.cursor)
    }

    pub(super) fn caret(&self) -> Option<Area> {
        let page = self.page.as_ref().filter(|_| self.has_keyboard)?;
        Some(page.caret)
    }

    pub(super) fn popup(&self) -> Option<(Area, &NativeSurface)> {
        Some((self.page.as_ref()?.popup?, &self.stage.popup))
    }

    pub(super) fn surface(&self) -> &NativeSurface {
        &self.stage.page
    }
}

#[cfg(test)]
mod tests;
