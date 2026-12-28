use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;

use cef::rc::Rc as _;
use cef::{
    Browser, Callback, CefString, Frame, ImplPreferenceManager, ImplRequest, ImplRequestContext,
    ImplRequestContextHandler, ImplResourceRequestHandler, ImplValue, Request, RequestContext,
    RequestContextHandler, RequestContextSettings, ResourceRequestHandler, Response, ReturnValue,
    WrapRequestContextHandler, WrapResourceRequestHandler, wrap_request_context_handler,
    wrap_resource_request_handler,
};

use crate::files::{Factory, Files};
use crate::note;
use crate::run::Event;
use crate::scheme::SCHEME;
use crate::tab::say;
use krad_artifacts::wire::{EngineMsg, MAX_PAGE_LOADS, TabId};

const NETWORK_PREDICTION_NEVER: i32 = 2;
const DIRECT_WEBRTC_OFF: &str = "disable_non_proxied_udp";
const RANDOM_SOURCE: &str = "/dev/urandom";
const ORIGIN_BYTES: usize = 16;

pub const CSP: &str = "sandbox allow-scripts allow-same-origin; default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' data: blob:; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'";

pub struct Grant {
    pub tab: TabId,
    pub origin: String,
    pub host: String,
    ready: AtomicBool,
    revoked: AtomicBool,
    loads: Arc<AtomicUsize>,
    pub out: Sender<EngineMsg>,
}

pub struct Load(Arc<AtomicUsize>);

impl Drop for Load {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Grant {
    pub fn new(tab: TabId, out: Sender<EngineMsg>) -> std::io::Result<Arc<Self>> {
        use std::io::Read as _;
        let mut bytes = [0; ORIGIN_BYTES];
        std::fs::File::open(RANDOM_SOURCE)?.read_exact(&mut bytes)?;
        let host = format!("a{}", bytes.map(|byte: u8| format!("{byte:02x}")).concat());
        Ok(Arc::new(Self {
            tab,
            origin: format!("{SCHEME}://{host}"),
            host,
            ready: AtomicBool::new(false),
            revoked: AtomicBool::new(false),
            loads: Arc::default(),
            out,
        }))
    }

    pub fn open(&self) -> bool {
        self.ready.load(Ordering::Acquire) && !self.revoked.load(Ordering::Acquire)
    }

    pub fn revoke(&self) {
        self.revoked.store(true, Ordering::Release);
    }

    pub fn load(&self) -> Option<Load> {
        self.loads
            .try_update(Ordering::AcqRel, Ordering::Acquire, |loads| {
                (loads < MAX_PAGE_LOADS).then_some(loads + 1)
            })
            .ok()
            .map(|_| Load(self.loads.clone()))
    }

    pub fn owns(&self, url: &str) -> bool {
        url.strip_prefix(self.origin.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }

    pub fn blocked(&self, what: String) {
        say(
            &self.out,
            EngineMsg::Blocked {
                tab: self.tab,
                what,
            },
        );
    }
}

pub fn filter(
    grant: &Arc<Grant>,
    is_navigation: bool,
    main_frame: bool,
    initiator: Option<&CefString>,
) -> ResourceRequestHandler {
    let initiator = initiator.map_or_default(CefString::to_string);
    let browser_made = is_navigation && main_frame && matches!(initiator.as_str(), "" | "null");
    Filter::new(grant.clone(), browser_made || grant.owns(&initiator))
}

wrap_resource_request_handler! {
    struct Filter {
        grant: Arc<Grant>,
        initiator_ok: bool,
    }
    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let url = request.map_or_default(|r| CefString::from(&r.url()).to_string());
            if url == "about:blank" {
                return ReturnValue::CONTINUE;
            }
            if self.grant.open() && self.initiator_ok && self.grant.owns(&url) {
                return ReturnValue::CONTINUE;
            }
            self.grant.blocked(url);
            ReturnValue::CANCEL
        }

        fn on_resource_redirect(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _response: Option<&mut Response>,
            new_url: Option<&mut CefString>,
        ) {
            if let Some(url) = new_url && !self.grant.owns(&url.to_string()) {
                *url = CefString::from("");
            }
        }

        fn on_protocol_execution(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            allow_os_execution: Option<&mut std::os::raw::c_int>,
        ) {
            if let Some(allow) = allow_os_execution {
                *allow = 0;
            }
        }
    }
}

wrap_request_context_handler! {
    struct ContextHandler {
        grant: Arc<Grant>,
        files: Arc<Files>,
        events: Sender<Event>,
    }
    impl RequestContextHandler {
        fn on_request_context_initialized(&self, request_context: Option<&mut RequestContext>) {
            let Some(ctx) = request_context else { return };
            if !lock_down(ctx) {
                tell(&self.events, Event::ContextFailed(self.grant.tab));
                return;
            }
            let mut factory = Factory::new(self.grant.clone(), self.files.clone());
            let registered = ctx.register_scheme_handler_factory(
                Some(&CefString::from(SCHEME)),
                Some(&CefString::from(self.grant.host.as_str())),
                Some(&mut factory),
            );
            if registered == 0 {
                tell(&self.events, Event::ContextFailed(self.grant.tab));
                return;
            }
            self.grant.ready.store(true, Ordering::Release);
            tell(&self.events, Event::ContextReady(self.grant.tab));
        }

        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _is_navigation: std::os::raw::c_int,
            _is_download: std::os::raw::c_int,
            request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut std::os::raw::c_int>,
        ) -> Option<ResourceRequestHandler> {
            Some(filter(&self.grant, false, false, request_initiator))
        }
    }
}

fn tell(events: &Sender<Event>, event: Event) {
    if events.send(event).is_err() {
        note("a page was isolated after the engine stopped");
    }
}

pub fn context(
    grant: &Arc<Grant>,
    files: &Arc<Files>,
    events: &Sender<Event>,
) -> Option<RequestContext> {
    let mut handler = ContextHandler::new(grant.clone(), files.clone(), events.clone());
    cef::request_context_create_context(
        Some(&RequestContextSettings::default()),
        Some(&mut handler),
    )
}

fn lock_down(ctx: &RequestContext) -> bool {
    verified(
        ctx,
        "webrtc.ip_handling_policy",
        |v| {
            v.set_string(Some(&CefString::from(DIRECT_WEBRTC_OFF)));
        },
        |v| CefString::from(&v.string()).to_string() == DIRECT_WEBRTC_OFF,
    ) && verified(
        ctx,
        "net.network_prediction_options",
        |v| {
            v.set_int(NETWORK_PREDICTION_NEVER);
        },
        |v| v.int() == NETWORK_PREDICTION_NEVER,
    ) && verified(
        ctx,
        "net.quic_allowed",
        |v| {
            v.set_bool(0);
        },
        |v| v.bool() == 0,
    ) && verified(
        ctx,
        "printing.enabled",
        |v| {
            v.set_bool(0);
        },
        |v| v.bool() == 0,
    )
}

fn verified(
    ctx: &RequestContext,
    name: &str,
    write: impl Fn(&mut cef::Value),
    holds: impl Fn(&cef::Value) -> bool,
) -> bool {
    let key = CefString::from(name);
    let Some(mut value) = cef::value_create() else {
        return false;
    };
    write(&mut value);
    let mut error = CefString::from(" ");
    ctx.set_preference(Some(&key), Some(&mut value), Some(&mut error));
    let ok = ctx.preference(Some(&key)).is_some_and(|v| holds(&v));
    if !ok {
        note(&format!("setting {name} did not hold: {error}"));
    }
    ok
}
