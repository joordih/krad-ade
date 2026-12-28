use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use cef::rc::Rc as _;
use cef::{
    AcceleratedPaintInfo, Browser, BrowserSettings, CefString, Client, ContextMenuHandler,
    ContextMenuParams, CursorInfo, CursorType, DialogHandler, DictionaryValue, DisplayHandler,
    DownloadHandler, Errorcode, FileDialogCallback, FileDialogMode, Frame, ImplBrowser,
    ImplBrowserHost, ImplClient, ImplContextMenuHandler, ImplDialogHandler, ImplDisplayHandler,
    ImplDownloadHandler, ImplFileDialogCallback, ImplFrame, ImplJsdialogHandler,
    ImplLifeSpanHandler, ImplLoadHandler, ImplMediaAccessCallback, ImplMenuModel,
    ImplPermissionHandler, ImplPermissionPromptCallback, ImplRenderHandler, ImplRequest,
    ImplRequestHandler, JsdialogCallback, JsdialogHandler, JsdialogType, LifeSpanHandler,
    LoadHandler, LogSeverity, MediaAccessCallback, MenuModel, PaintElementType, PermissionHandler,
    PermissionPromptCallback, PopupFeatures, Range, Rect, RenderHandler, Request, RequestContext,
    RequestHandler, ResourceRequestHandler, ScreenInfo, TerminationStatus, TransitionType,
    WindowInfo, WindowOpenDisposition, WrapClient, WrapContextMenuHandler, WrapDialogHandler,
    WrapDisplayHandler, WrapDownloadHandler, WrapJsdialogHandler, WrapLifeSpanHandler,
    WrapLoadHandler, WrapPermissionHandler, WrapRenderHandler, WrapRequestHandler, wrap_client,
    wrap_context_menu_handler, wrap_dialog_handler, wrap_display_handler, wrap_download_handler,
    wrap_jsdialog_handler, wrap_life_span_handler, wrap_load_handler, wrap_permission_handler,
    wrap_render_handler, wrap_request_handler,
};

use crate::isolation::{self, Grant};
use crate::run::Event;
use crate::{mach_tx, note};
use krad_artifacts::wire::{Area, EngineMsg, Layer, PageCursor, TabId, Viewport};

type CInt = std::os::raw::c_int;

const WHITE: u32 = 0xFFFF_FFFF;
const BLANK: &str = "about:blank";
const SOURCE_DOCUMENT: &str = "about:srcdoc";
const SMALLEST_SCREEN: (f32, f32) = (1920.0, 1080.0);
const COLOR_DEPTH: i32 = 32;
const COMPONENT_DEPTH: i32 = 8;

pub fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn say(out: &Sender<EngineMsg>, message: EngineMsg) {
    if out.send(message).is_err() {
        note("the app left before a message reached it");
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a float to integer cast saturates, and no page is that large"
)]
pub const fn whole(value: f32) -> i32 {
    value.round() as i32
}

#[expect(
    clippy::cast_precision_loss,
    reason = "positions in a page are far below the precision of a float"
)]
fn area(rect: &Rect) -> Area {
    Area {
        x: rect.x as f32,
        y: rect.y as f32,
        width: rect.width as f32,
        height: rect.height as f32,
    }
}

#[derive(Clone)]
pub struct Shared {
    pub grant: Arc<Grant>,
    pub viewport: Arc<Mutex<Viewport>>,
    pub shown: Arc<AtomicBool>,
    pub started: Arc<AtomicBool>,
    pub frame_port: Arc<AtomicU32>,
    pub frames: Arc<AtomicU64>,
    pub events: Sender<Event>,
}

impl Shared {
    pub fn is_shown(&self) -> bool {
        self.shown.load(Ordering::Acquire)
    }

    fn tab(&self) -> TabId {
        self.grant.tab
    }

    fn say(&self, message: EngineMsg) {
        say(&self.grant.out, message);
    }

    fn blocked(&self, what: &str, target: Option<&CefString>) {
        self.grant.blocked(match target {
            Some(target) => format!("{what} {target}"),
            None => what.to_owned(),
        });
    }

    fn failed(&self, reason: String) {
        self.say(EngineMsg::Failed {
            tab: self.tab(),
            reason,
        });
    }
}

pub struct Tab {
    pub browser: Browser,
    pub host: cef::BrowserHost,
    pub shared: Shared,
    pub held: u32,
    pub entry: String,
    _context: RequestContext,
}

pub fn create(
    shared: Shared,
    mut context: RequestContext,
    entry: String,
    frames_per_second: i32,
) -> Option<Tab> {
    let mut window = WindowInfo::default().set_as_windowless(std::ptr::null_mut());
    window.shared_texture_enabled = 1;
    let settings = BrowserSettings {
        windowless_frame_rate: frames_per_second,
        background_color: WHITE,
        ..Default::default()
    };
    let mut client = TabClient::new(shared.clone());
    let browser = cef::browser_host_create_browser_sync(
        Some(&window),
        Some(&mut client),
        Some(&CefString::from(BLANK)),
        Some(&settings),
        None,
        Some(&mut context),
    )?;
    let host = browser.host()?;
    Some(Tab {
        browser,
        host,
        shared,
        held: 0,
        entry,
        _context: context,
    })
}

wrap_client! {
    struct TabClient {
        shared: Shared,
    }
    impl Client {
        fn render_handler(&self) -> Option<RenderHandler> { Some(Render::new(self.shared.clone())) }
        fn request_handler(&self) -> Option<RequestHandler> { Some(Requests::new(self.shared.clone())) }
        fn display_handler(&self) -> Option<DisplayHandler> { Some(Display::new(self.shared.clone())) }
        fn load_handler(&self) -> Option<LoadHandler> { Some(Load::new(self.shared.clone())) }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(Life::new(self.shared.clone())) }
        fn download_handler(&self) -> Option<DownloadHandler> { Some(Downloads::new(self.shared.clone())) }
        fn permission_handler(&self) -> Option<PermissionHandler> { Some(Permissions::new(self.shared.clone())) }
        fn dialog_handler(&self) -> Option<DialogHandler> { Some(Dialogs::new(self.shared.clone())) }
        fn jsdialog_handler(&self) -> Option<JsdialogHandler> { Some(JsDialogs::new(self.shared.clone())) }
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> { Some(Menus::new(())) }
    }
}

wrap_render_handler! {
    struct Render {
        shared: Shared,
    }
    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            let Some(rect) = rect else { return };
            let view = *locked(&self.shared.viewport);
            *rect = Rect { x: 0, y: 0, width: whole(view.width).max(1), height: whole(view.height).max(1) };
        }

        fn screen_info(&self, _browser: Option<&mut Browser>, screen_info: Option<&mut ScreenInfo>) -> CInt {
            let Some(info) = screen_info else { return 0 };
            let view = *locked(&self.shared.viewport);
            let rect = Rect { x: 0, y: 0, width: whole(view.width.max(SMALLEST_SCREEN.0)), height: whole(view.height.max(SMALLEST_SCREEN.1)) };
            info.device_scale_factor = view.scale;
            info.depth = COLOR_DEPTH;
            info.depth_per_component = COMPONENT_DEPTH;
            info.rect = rect.clone();
            info.available_rect = rect;
            1
        }

        fn on_popup_show(&self, _browser: Option<&mut Browser>, show: CInt) {
            if show == 0 {
                self.shared.say(EngineMsg::Popup { tab: self.shared.tab(), area: None });
            }
        }

        fn on_popup_size(&self, _browser: Option<&mut Browser>, rect: Option<&Rect>) {
            let Some(rect) = rect else { return };
            self.shared.say(EngineMsg::Popup {
                tab: self.shared.tab(),
                area: Some(area(rect)),
            });
        }

        fn on_accelerated_paint(
            &self,
            _browser: Option<&mut Browser>,
            type_: PaintElementType,
            _dirty_rects: Option<&[Rect]>,
            info: Option<&AcceleratedPaintInfo>,
        ) {
            let Some(info) = info else { return };
            if !self.shared.is_shown() || !self.shared.started.load(Ordering::Acquire) {
                return;
            }
            let layer = if type_ == PaintElementType::POPUP { Layer::Popup } else { Layer::Page };
            let id = self.shared.frames.fetch_add(1, Ordering::Relaxed) + 1;
            let size = &info.extra.coded_size;
            // SAFETY: CEF keeps the surface alive for this call and the port takes its own reference.
            let sent = unsafe {
                mach_tx::send_surface(
                    self.shared.frame_port.load(Ordering::Relaxed),
                    self.shared.tab(),
                    layer,
                    id,
                    (size.width.unsigned_abs(), size.height.unsigned_abs()),
                    info.shared_texture_io_surface,
                )
            };
            if !sent && self.shared.events.send(Event::FrameLost(self.shared.tab())).is_err() {
                note("a frame was lost while stopping");
            }
        }

        fn on_ime_composition_range_changed(
            &self,
            _browser: Option<&mut Browser>,
            _selected_range: Option<&Range>,
            character_bounds: Option<&[Rect]>,
        ) {
            if let Some(last) = character_bounds.and_then(<[Rect]>::last) {
                let last = area(last);
                self.shared.say(EngineMsg::Caret {
                    tab: self.shared.tab(),
                    at: Area { x: last.x + last.width, width: 0.0, ..last },
                });
            }
        }
    }
}

wrap_request_handler! {
    struct Requests {
        shared: Shared,
    }
    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: CInt,
            _is_redirect: CInt,
        ) -> CInt {
            let url = request.map_or_default(|r| CefString::from(&r.url()).to_string());
            if url == BLANK || url == SOURCE_DOCUMENT || self.shared.grant.owns(&url) {
                return 0;
            }
            self.shared.grant.blocked(format!("navigation {url}"));
            1
        }

        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            is_navigation: CInt,
            _is_download: CInt,
            request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut CInt>,
        ) -> Option<ResourceRequestHandler> {
            let main = frame.is_some_and(|f| f.is_main() == 1);
            Some(isolation::filter(&self.shared.grant, is_navigation != 0, main, request_initiator))
        }

        fn on_render_process_terminated(
            &self,
            _browser: Option<&mut Browser>,
            _status: TerminationStatus,
            error_code: CInt,
            _error_string: Option<&CefString>,
        ) {
            self.shared.failed(format!("the page crashed ({error_code})"));
        }
    }
}

wrap_display_handler! {
    struct Display {
        shared: Shared,
    }
    impl DisplayHandler {
        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: CInt,
        ) -> CInt {
            if let Some(text) = message {
                self.shared.say(EngineMsg::Console { tab: self.shared.tab(), text: text.to_string() });
            }
            1
        }

        fn on_cursor_change(
            &self,
            _browser: Option<&mut Browser>,
            _cursor: *mut u8,
            type_: CursorType,
            _custom_cursor_info: Option<&CursorInfo>,
        ) -> CInt {
            let cursor = match type_ {
                CursorType::HAND => PageCursor::Hand,
                CursorType::IBEAM => PageCursor::Text,
                _ => PageCursor::Arrow,
            };
            self.shared.say(EngineMsg::Cursor { tab: self.shared.tab(), cursor });
            1
        }
    }
}

wrap_load_handler! {
    struct Load {
        shared: Shared,
    }
    impl LoadHandler {
        fn on_load_start(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _transition_type: TransitionType) {
            let Some(frame) = frame else { return };
            if frame.is_main() == 1 && self.shared.grant.owns(&CefString::from(&frame.url()).to_string()) {
                self.shared.started.store(true, Ordering::Release);
            }
        }

        fn on_load_end(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _http_status_code: CInt) {
            let Some(frame) = frame else { return };
            if frame.is_main() == 1 && self.shared.grant.owns(&CefString::from(&frame.url()).to_string()) {
                self.shared.say(EngineMsg::Loaded { tab: self.shared.tab() });
                if let Some(host) = browser.and_then(|b| b.host()) {
                    host.invalidate(PaintElementType::VIEW);
                }
            }
        }

        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error_code: Errorcode,
            error_text: Option<&CefString>,
            _failed_url: Option<&CefString>,
        ) {
            if error_code != Errorcode::ABORTED && frame.is_some_and(|f| f.is_main() == 1) {
                let reason = error_text.map_or_default(CefString::to_string);
                self.shared.failed(reason);
            }
        }
    }
}

wrap_life_span_handler! {
    struct Life {
        shared: Shared,
    }
    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: CInt,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: CInt,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut CInt>,
        ) -> CInt {
            self.shared.blocked("popup", target_url);
            1
        }

        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            if self.shared.events.send(Event::TabClosed(self.shared.tab())).is_err() {
                note("a page closed after the engine stopped");
            }
        }
    }
}

wrap_download_handler! {
    struct Downloads {
        shared: Shared,
    }
    impl DownloadHandler {
        fn can_download(&self, _browser: Option<&mut Browser>, url: Option<&CefString>, _request_method: Option<&CefString>) -> CInt {
            self.shared.blocked("download", url);
            0
        }
    }
}

wrap_permission_handler! {
    struct Permissions {
        shared: Shared,
    }
    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> CInt {
            self.shared.grant.blocked(format!("media {requested_permissions}"));
            if let Some(callback) = callback {
                callback.cancel();
            }
            1
        }

        fn on_show_permission_prompt(
            &self,
            _browser: Option<&mut Browser>,
            _prompt_id: u64,
            _requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> CInt {
            self.shared.grant.blocked(format!("permission {requested_permissions}"));
            if let Some(callback) = callback {
                callback.cont(cef::sys::cef_permission_request_result_t::CEF_PERMISSION_RESULT_DENY.into());
            }
            1
        }
    }
}

wrap_dialog_handler! {
    struct Dialogs {
        shared: Shared,
    }
    impl DialogHandler {
        fn on_file_dialog(
            &self,
            _browser: Option<&mut Browser>,
            _mode: FileDialogMode,
            _title: Option<&CefString>,
            _default_file_path: Option<&CefString>,
            _accept_filters: Option<&mut cef::CefStringList>,
            _accept_extensions: Option<&mut cef::CefStringList>,
            _accept_descriptions: Option<&mut cef::CefStringList>,
            callback: Option<&mut FileDialogCallback>,
        ) -> CInt {
            self.shared.blocked("file dialog", None);
            if let Some(callback) = callback {
                callback.cancel();
            }
            1
        }
    }
}

wrap_jsdialog_handler! {
    struct JsDialogs {
        shared: Shared,
    }
    impl JsdialogHandler {
        fn on_jsdialog(
            &self,
            _browser: Option<&mut Browser>,
            _origin_url: Option<&CefString>,
            _dialog_type: JsdialogType,
            _message_text: Option<&CefString>,
            _default_prompt_text: Option<&CefString>,
            _callback: Option<&mut JsdialogCallback>,
            suppress_message: Option<&mut CInt>,
        ) -> CInt {
            self.shared.blocked("dialog", None);
            if let Some(suppress) = suppress_message {
                *suppress = 1;
            }
            0
        }
    }
}

wrap_context_menu_handler! {
    struct Menus {
        nothing: (),
    }
    impl ContextMenuHandler {
        fn on_before_context_menu(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            if let Some(model) = model {
                model.clear();
            }
        }
    }
}
