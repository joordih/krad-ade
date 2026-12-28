use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use cef::rc::Rc as _;
use cef::{
    Browser, Callback, CefString, Frame, ImplCallback, ImplRequest, ImplResourceHandler,
    ImplResponse, ImplSchemeHandlerFactory, Request, ResourceHandler, ResourceReadCallback,
    Response, SchemeHandlerFactory, WrapResourceHandler, WrapSchemeHandlerFactory,
    wrap_resource_handler, wrap_scheme_handler_factory,
};

use crate::isolation::{CSP, Grant, Load};
use crate::tab::{locked, say};
use krad_artifacts::wire::{EngineMsg, FileRequest, MAX_PAGE_LOADS, ServedFile, TabId};

const METHOD: &str = "GET";
const CHARSET: &str = "utf-8";
const FOUND: i32 = 200;
const NOT_FOUND: i32 = 404;
const TOO_MANY: i32 = 429;
const MISSING_MIME: &str = "text/plain";

const HEADERS: &[(&str, &str)] = &[
    ("Content-Security-Policy", CSP),
    ("Cross-Origin-Resource-Policy", "same-origin"),
    ("X-DNS-Prefetch-Control", "off"),
    ("Referrer-Policy", "no-referrer"),
    ("Cache-Control", "no-store"),
    ("X-Content-Type-Options", "nosniff"),
];

#[derive(Default)]
pub struct Files {
    next: AtomicU64,
    waiting: Mutex<HashMap<FileRequest, Waiting>>,
}

struct Waiting {
    tab: TabId,
    answer: Arc<Mutex<Answer>>,
}

#[derive(Default)]
pub struct Answer {
    file: Option<ServedFile>,
    sent: usize,
    callback: Option<Callback>,
    request: Option<FileRequest>,
    load: Option<Load>,
}

impl Answer {
    fn status(&self) -> i32 {
        match (&self.file, &self.load) {
            (Some(_), _) => FOUND,
            (None, Some(_)) => NOT_FOUND,
            (None, None) => TOO_MANY,
        }
    }
}

impl Files {
    pub fn answer(&self, request: FileRequest, file: Option<ServedFile>) {
        let Some(waiting) = locked(&self.waiting).remove(&request) else {
            return;
        };
        let callback = {
            let mut answer = locked(&waiting.answer);
            answer.file = file;
            answer.callback.take()
        };
        if let Some(callback) = callback {
            callback.cont();
        }
    }

    pub fn forget(&self, tab: TabId) {
        locked(&self.waiting).retain(|_, waiting| waiting.tab != tab);
    }
}

wrap_scheme_handler_factory! {
    pub struct Factory {
        grant: Arc<Grant>,
        files: Arc<Files>,
    }
    impl SchemeHandlerFactory {
        fn create(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _scheme_name: Option<&CefString>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let request = request?;
            let url = CefString::from(&request.url()).to_string();
            let method = CefString::from(&request.method()).to_string();
            if !self.grant.open() || !self.grant.owns(&url) || method != METHOD {
                return None;
            }
            let path = url[self.grant.origin.len()..].split(['?', '#']).next().unwrap_or_default().to_owned();
            Some(Served::new(self.grant.clone(), self.files.clone(), path, Arc::default()))
        }
    }
}

wrap_resource_handler! {
    struct Served {
        grant: Arc<Grant>,
        files: Arc<Files>,
        path: String,
        answer: Arc<Mutex<Answer>>,
    }
    impl ResourceHandler {
        fn open(
            &self,
            _request: Option<&mut Request>,
            handle_request: Option<&mut std::os::raw::c_int>,
            callback: Option<&mut Callback>,
        ) -> std::os::raw::c_int {
            let load = self.grant.load();
            if let Some(handled) = handle_request {
                *handled = i32::from(load.is_none());
            }
            if load.is_none() {
                self.grant.blocked(format!("more than {MAX_PAGE_LOADS} files at once"));
                return 1;
            }
            let request = FileRequest(self.files.next.fetch_add(1, Ordering::Relaxed));
            {
                let mut answer = locked(&self.answer);
                answer.callback = callback.cloned();
                answer.request = Some(request);
                answer.load = load;
            }
            let waiting = Waiting { tab: self.grant.tab, answer: self.answer.clone() };
            locked(&self.files.waiting).insert(request, waiting);
            say(&self.grant.out, EngineMsg::Fetch { request, tab: self.grant.tab, path: self.path.clone() });
            1
        }

        fn cancel(&self) {
            let Answer { request, .. } = std::mem::take(&mut *locked(&self.answer));
            if let Some(request) = request {
                locked(&self.files.waiting).remove(&request);
            }
        }

        fn response_headers(
            &self,
            response: Option<&mut Response>,
            response_length: Option<&mut i64>,
            _redirect_url: Option<&mut CefString>,
        ) {
            let answer = locked(&self.answer);
            if let Some(response) = response {
                response.set_status(answer.status());
                response.set_mime_type(Some(&CefString::from(answer.file.as_ref().map_or(MISSING_MIME, |file| &file.mime))));
                response.set_charset(Some(&CefString::from(CHARSET)));
                for (name, value) in HEADERS {
                    response.set_header_by_name(Some(&CefString::from(*name)), Some(&CefString::from(*value)), 1);
                }
            }
            if let Some(length) = response_length {
                *length = i64::try_from(answer.file.as_ref().map_or(0, |file| file.text.len())).unwrap_or(i64::MAX);
            }
        }

        fn read(
            &self,
            data_out: *mut u8,
            bytes_to_read: std::os::raw::c_int,
            bytes_read: Option<&mut std::os::raw::c_int>,
            _callback: Option<&mut ResourceReadCallback>,
        ) -> std::os::raw::c_int {
            let Some(read) = bytes_read else { return 0 };
            let mut answer = locked(&self.answer);
            let left = answer.file.as_ref().and_then(|file| file.text.as_bytes().get(answer.sent..)).unwrap_or_default();
            let count = left.len().min(usize::try_from(bytes_to_read).unwrap_or(0));
            if count == 0 || data_out.is_null() || !self.grant.open() {
                *read = 0;
                return 0;
            }
            // SAFETY: CEF gives a buffer of `bytes_to_read` bytes and `count` never exceeds it.
            unsafe { std::ptr::copy_nonoverlapping(left.as_ptr(), data_out, count) };
            answer.sent += count;
            *read = i32::try_from(count).unwrap_or_default();
            1
        }
    }
}
