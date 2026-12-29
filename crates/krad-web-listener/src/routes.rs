use futures::StreamExt as _;
use krad_domain::{DeviceName, InstallId, Pairing, PairingCode, Settings};
use krad_domain::{EnvironmentName, PairingPermission};
use krad_protocol::{Answer, Command, Event, EventKind, Feed, FileAsk, FileCommand, Reply};
use krad_runner::{RedeemRefusal, RuntimeServer, WaitError};
use krad_store::UserThemesError;
use serde::{Deserialize, Serialize};
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;
use tungstenite::handshake::derive_accept_key;
use tungstenite::protocol::Role;
use tungstenite::WebSocket;

use crate::assets::{asset, Asset};
use crate::cookie::{clear_pairing, pairing_of, set_pairing};
use crate::guard::Guard;
use crate::http::{read_request, HttpError, Request, Response, STRICT_TRANSPORT, UPLOAD_PATH};
use crate::listener::Admitted;
use crate::push::{Push, Subscription};
use crate::socket::{self, WebStream};
use crate::stopping::Stopping;
use crate::themes::ThemeCatalog;
use crate::tls::Wire;

pub(crate) const RUNTIME_PATH: &str = "/runtime";
pub(crate) const PAIRING_PATH: &str = "/pairing";
pub(crate) const THEME_PATH: &str = "/theme.css";
pub(crate) const THEMES_PATH: &str = "/themes";
pub(crate) const PUSH_PATH: &str = "/push";
const CSS: &str = "text/css; charset=utf-8";
const THEME_THREAD: &str = "krad-web-theme";
pub(crate) const HEAD_TIMEOUT: Duration = Duration::from_secs(15);
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(30);
const JSON: &str = "application/json";
const HEAD: &str = "HEAD";

const OK: (u16, &str) = (200, "OK");
const NO_CONTENT: (u16, &str) = (204, "No Content");
const BAD_REQUEST: (u16, &str) = (400, "Bad Request");
const FORBIDDEN: (u16, &str) = (403, "Forbidden");
const NOT_FOUND: (u16, &str) = (404, "Not Found");
const METHOD_NOT_ALLOWED: (u16, &str) = (405, "Method Not Allowed");
const TOO_LARGE: (u16, &str) = (413, "Content Too Large");
const TOO_MANY: (u16, &str) = (429, "Too Many Requests");
const FAILED: (u16, &str) = (500, "Internal Server Error");
const UNAVAILABLE: (u16, &str) = (503, "Service Unavailable");
const GATEWAY_TIMEOUT: (u16, &str) = (504, "Gateway Timeout");
const SWITCHING: &str = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ";

#[derive(Deserialize)]
struct Redeem {
    code: PairingCode,
    install: InstallId,
    device: DeviceName,
}

#[derive(Deserialize)]
struct Lapsed {
    endpoint: String,
}

#[derive(Serialize)]
struct PushKey {
    key: String,
}

#[derive(Serialize)]
struct Refusal<'a> {
    error: &'a str,
}

const fn themes_refusal(error: &UserThemesError) -> &'static str {
    match error {
        UserThemesError::Unreadable(_) => "the themes could not be read",
        UserThemesError::OverLimit => "the themes are over the size limit",
    }
}

pub(crate) struct ThemeCache {
    cached: Mutex<Option<Vec<u8>>>,
}

impl ThemeCache {
    pub(crate) fn start(server: &Arc<RuntimeServer>, stopping: &Stopping) -> Arc<Self> {
        let cache = Arc::new(Self {
            cached: Mutex::new(None),
        });
        let handle = server.handle.clone();
        let watcher = Arc::clone(&cache);
        let stopping = stopping.clone();
        let _ = thread::Builder::new()
            .name(THEME_THREAD.to_owned())
            .spawn(move || {
                let library = krad_palette::theme_library(krad_store::read_user_themes());
                let mut feed = handle.subscribe();
                drop(handle);
                while let Some(item) = futures::executor::block_on(feed.next()) {
                    if stopping.stopped() {
                        break;
                    }
                    let settings = match item {
                        Feed::Snapshot(snapshot) => Some(snapshot.settings),
                        Feed::Event(Event {
                            kind: EventKind::SettingsChanged { settings },
                            ..
                        }) => Some(settings),
                        Feed::Event(_) => None,
                    };
                    if let Some(settings) = settings {
                        let css = krad_palette::settings_css(&settings, &library).into_bytes();
                        *watcher
                            .cached
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner) = Some(css);
                    }
                }
            });
        cache
    }

    fn css(&self, server: &RuntimeServer) -> Option<Vec<u8>> {
        if let Some(cached) = self
            .cached
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Some(cached);
        }
        let settings: Settings = futures::executor::block_on(server.handle.settings()).ok()?;
        let library = krad_palette::theme_library(krad_store::read_user_themes());
        let css = krad_palette::settings_css(&settings, &library).into_bytes();
        *self.cached.lock().unwrap_or_else(PoisonError::into_inner) = Some(css.clone());
        Some(css)
    }
}

pub(crate) struct Routes {
    pub(crate) server: Arc<RuntimeServer>,
    pub(crate) guard: Guard,
    pub(crate) secure: bool,
    pub(crate) streams: SyncSender<WebStream>,
    pub(crate) push: Option<Arc<Push>>,
    pub(crate) theme: Arc<ThemeCache>,
    pub(crate) stopping: Stopping,
}

enum Next {
    Keep,
    Close,
    Upgrade(Option<Pairing>),
}

fn status((status, reason): (u16, &'static str)) -> Response<'static> {
    Response::new(status, reason)
}

impl Routes {
    pub(crate) fn serve(&self, mut wire: Wire, admitted: Admitted) {
        if let Err(error) = wire.set_read_timeout(HEAD_TIMEOUT) {
            tracing::debug!(%error, "a web connection could not be timed");
            return;
        }
        let mut pending = Vec::new();
        loop {
            let request = match read_request(&mut wire, &mut pending) {
                Ok(Some(request)) => request,
                Ok(None) => return,
                Err(HttpError::BodyTooLarge) => {
                    self.answer(&mut wire, &status(TOO_LARGE));
                    return;
                }
                Err(error) => {
                    tracing::debug!(%error, "a web request could not be read");
                    return;
                }
            };
            let closes = request.closes();
            match self.route(&mut wire, &request) {
                Next::Upgrade(pairing) => return self.hand_over(wire, pending, pairing, admitted),
                Next::Close => return,
                Next::Keep if closes => return,
                Next::Keep => {}
            }
        }
    }

    fn hand_over(
        &self,
        wire: Wire,
        pending: Vec<u8>,
        pairing: Option<Pairing>,
        admitted: Admitted,
    ) {
        let socket =
            WebSocket::from_partially_read(wire, pending, Role::Server, Some(socket::config()));
        match socket::start(socket, pairing, self.stopping.clone(), admitted) {
            Ok(stream) => {
                if self.streams.send(stream).is_err() {
                    tracing::debug!("the runtime stopped taking web connections");
                }
            }
            Err(error) => tracing::debug!(%error, "a web socket could not start"),
        }
    }

    fn answer(&self, wire: &mut Wire, response: &Response<'_>) -> Next {
        write_response(wire, self.secure, response)
    }

    fn refuse(&self, wire: &mut Wire, code: (u16, &'static str), error: &str) -> Next {
        let body = serde_json::to_vec(&Refusal { error }).unwrap_or_default();
        self.answer(wire, &status(code).with_body(JSON, &body))
    }

    fn route(&self, wire: &mut Wire, request: &Request) -> Next {
        if !self.guard.known_host(request) {
            return write_read_refusal(wire, self.secure, request, FORBIDDEN, "unknown host");
        }
        let path = request.path.split('?').next().unwrap_or_default();
        match (request.method.as_str(), path) {
            ("GET", RUNTIME_PATH) => self.upgrade(wire, request),
            ("POST", PAIRING_PATH) => self.pair(wire, request),
            ("DELETE", PAIRING_PATH) => self.forget(wire, request),
            ("GET", THEME_PATH) => self.theme(wire),
            ("GET", THEMES_PATH) => self.themes(wire, request),
            ("POST", UPLOAD_PATH) => self.upload(wire, request),
            ("GET" | "POST" | "DELETE", PUSH_PATH) => self.push(wire, request),
            ("GET" | HEAD, _) => write_file(wire, self.secure, request, asset(path)),
            _ => self.answer(wire, &status(METHOD_NOT_ALLOWED)),
        }
    }

    fn pair(&self, wire: &mut Wire, request: &Request) -> Next {
        if !self.guard.same_origin(request) {
            return self.refuse(wire, FORBIDDEN, "cross-origin request");
        }
        let Ok(redeem) = serde_json::from_slice::<Redeem>(&request.body) else {
            return self.refuse(
                wire,
                BAD_REQUEST,
                "expected a code, an install and a device",
            );
        };
        match self
            .server
            .redeem(&redeem.code, &redeem.install, redeem.device)
        {
            Ok((token, permissions)) => {
                let pairing = Pairing {
                    install: redeem.install,
                    token,
                };
                let body = serde_json::to_vec(&permissions).unwrap_or_default();
                let response = status(OK)
                    .with_body(JSON, &body)
                    .with_header(set_pairing(&pairing, self.secure));
                self.answer(wire, &response)
            }
            Err(refusal) => {
                let code = match &refusal {
                    RedeemRefusal::UnknownCode => NOT_FOUND,
                    RedeemRefusal::TooManyTries => TOO_MANY,
                    RedeemRefusal::NotKept(error) => {
                        tracing::warn!(%error, "a web pairing could not be kept");
                        FAILED
                    }
                };
                self.refuse(wire, code, &refusal.to_string())
            }
        }
    }

    fn theme(&self, wire: &mut Wire) -> Next {
        let Some(css) = self.theme.css(&self.server) else {
            return self.answer(wire, &status(UNAVAILABLE));
        };
        self.answer(wire, &status(OK).with_body(CSS, &css))
    }

    fn themes(&self, wire: &mut Wire, request: &Request) -> Next {
        if !self.guard.same_origin(request) {
            return self.refuse(wire, FORBIDDEN, "cross-origin request");
        }
        let allowed = pairing_of(request)
            .and_then(|pairing| self.server.authorize(&pairing))
            .is_some_and(|permissions| permissions.allows(PairingPermission::Read));
        if !allowed {
            return self.refuse(wire, FORBIDDEN, "this device may not read themes");
        }
        let Ok(settings) = futures::executor::block_on(self.server.handle.settings()) else {
            return self.answer(wire, &status(UNAVAILABLE));
        };
        let user = match krad_store::read_bounded_user_themes() {
            Ok(user) => user,
            Err(error) => {
                tracing::warn!(%error, "the theme catalog could not be read");
                return self.refuse(wire, FAILED, themes_refusal(&error));
            }
        };
        let catalog = ThemeCatalog::new(&settings, user);
        match serde_json::to_vec(&catalog) {
            Ok(body) => self.answer(wire, &status(OK).with_body(JSON, &body)),
            Err(error) => {
                tracing::warn!(%error, "the theme catalog could not be written");
                self.answer(wire, &status(FAILED))
            }
        }
    }

    fn upload(&self, wire: &mut Wire, request: &Request) -> Next {
        if !self.guard.same_origin(request) {
            return self.refuse(wire, FORBIDDEN, "cross-origin request");
        }
        let allowed = pairing_of(request)
            .and_then(|pairing| self.server.authorize(&pairing))
            .is_some_and(|permissions| permissions.allows(PairingPermission::Drive));
        if !allowed {
            return self.refuse(wire, FORBIDDEN, "this browser may not upload files");
        }
        let (Some(environment), Some(dir), Some(name)) = (
            request.query("environment"),
            request.query("dir"),
            request.query("name"),
        ) else {
            return self.refuse(
                wire,
                BAD_REQUEST,
                "expected an environment, a dir and a name",
            );
        };
        let handle = &self.server.handle;
        let id = handle.next_request();
        let put = Command::File(FileCommand {
            environment: EnvironmentName::new(environment),
            ask: FileAsk::Put {
                dir: PathBuf::from(dir),
                name,
                bytes: request.body.clone(),
            },
        });
        let (reply, answer) = handle.send_asking(id, put);
        match futures::executor::block_on(reply) {
            Ok(Reply::Accepted) => {}
            Ok(Reply::Refused { message, .. }) => return self.refuse(wire, BAD_REQUEST, &message),
            Err(_) => return self.answer(wire, &status(UNAVAILABLE)),
        }
        write_upload_answer(wire, self.secure, answer.wait_timeout(UPLOAD_TIMEOUT))
    }

    fn push(&self, wire: &mut Wire, request: &Request) -> Next {
        if !self.guard.same_origin(request) {
            return self.refuse(wire, FORBIDDEN, "cross-origin request");
        }
        let allowed = pairing_of(request)
            .and_then(|pairing| self.server.authorize(&pairing))
            .is_some_and(|permissions| permissions.allows(PairingPermission::Read));
        if !allowed {
            return self.refuse(wire, FORBIDDEN, "this browser is not paired");
        }
        let Some(push) = &self.push else {
            return self.answer(wire, &status(UNAVAILABLE));
        };
        let kept = match request.method.as_str() {
            "GET" => {
                let body = serde_json::to_vec(&PushKey {
                    key: push.public_key(),
                })
                .unwrap_or_default();
                return self.answer(wire, &status(OK).with_body(JSON, &body));
            }
            "POST" => match serde_json::from_slice::<Subscription>(&request.body) {
                Ok(subscription) => push.subscribe(subscription),
                Err(_) => return self.refuse(wire, BAD_REQUEST, "expected a push subscription"),
            },
            _ => match serde_json::from_slice::<Lapsed>(&request.body) {
                Ok(lapsed) => push.unsubscribe(&lapsed.endpoint),
                Err(_) => return self.refuse(wire, BAD_REQUEST, "expected an endpoint"),
            },
        };
        match kept {
            Ok(()) => self.answer(wire, &status(NO_CONTENT)),
            Err(error) => self.refuse(wire, BAD_REQUEST, &error.to_string()),
        }
    }

    fn forget(&self, wire: &mut Wire, request: &Request) -> Next {
        if !self.guard.same_origin(request) {
            return self.refuse(wire, FORBIDDEN, "cross-origin request");
        }
        let response = status(NO_CONTENT).with_header(clear_pairing(self.secure));
        self.answer(wire, &response)
    }

    fn upgrade(&self, wire: &mut Wire, request: &Request) -> Next {
        if !self.guard.same_origin(request) {
            return self.refuse(wire, FORBIDDEN, "cross-origin request");
        }
        let key = request.header("sec-websocket-key");
        let upgrading =
            request.has_token("upgrade", "websocket") && request.has_token("connection", "upgrade");
        let (true, Some(key)) = (upgrading, key) else {
            return self.refuse(wire, BAD_REQUEST, "expected a web socket upgrade");
        };
        let transport = if self.secure { STRICT_TRANSPORT } else { "" };
        let answer = format!(
            "{SWITCHING}{}\r\n{transport}\r\n",
            derive_accept_key(key.as_bytes())
        );
        match wire
            .write_all(answer.as_bytes())
            .and_then(|()| wire.flush())
        {
            Ok(()) => Next::Upgrade(pairing_of(request)),
            Err(error) => {
                tracing::debug!(%error, "a web socket upgrade could not be answered");
                Next::Close
            }
        }
    }
}

fn write_response(wire: &mut impl std::io::Write, secure: bool, response: &Response<'_>) -> Next {
    next_after(response.write(wire, secure))
}

fn write_read(
    wire: &mut impl std::io::Write,
    secure: bool,
    request: &Request,
    response: &Response<'_>,
) -> Next {
    if request.method == HEAD {
        return next_after(response.write_head(wire, secure));
    }
    write_response(wire, secure, response)
}

fn write_file(
    wire: &mut impl std::io::Write,
    secure: bool,
    request: &Request,
    found: Option<Asset>,
) -> Next {
    let response = found.map_or_else(
        || status(NOT_FOUND),
        |found| status(OK).with_body(found.content_type, found.body),
    );
    write_read(wire, secure, request, &response)
}

fn next_after(written: std::io::Result<()>) -> Next {
    match written {
        Ok(()) => Next::Keep,
        Err(error) => {
            tracing::debug!(%error, "a web response could not be written");
            Next::Close
        }
    }
}

fn write_read_refusal(
    wire: &mut impl std::io::Write,
    secure: bool,
    request: &Request,
    code: (u16, &'static str),
    error: &str,
) -> Next {
    let body = serde_json::to_vec(&Refusal { error }).unwrap_or_default();
    write_read(wire, secure, request, &status(code).with_body(JSON, &body))
}

fn write_upload_answer(
    wire: &mut impl std::io::Write,
    secure: bool,
    answer: Result<Answer, WaitError>,
) -> Next {
    match answer {
        Ok(Answer::Placed { path }) => {
            let body = serde_json::to_vec(&serde_json::json!({ "path": path })).unwrap_or_default();
            write_response(wire, secure, &status(OK).with_body(JSON, &body))
        }
        Ok(Answer::Failed { message, .. }) => {
            let body = serde_json::to_vec(&Refusal { error: &message }).unwrap_or_default();
            write_response(wire, secure, &status(BAD_REQUEST).with_body(JSON, &body))
        }
        Ok(_) => {
            let body = serde_json::to_vec(&Refusal {
                error: "the runtime answered something else",
            })
            .unwrap_or_default();
            write_response(wire, secure, &status(FAILED).with_body(JSON, &body))
        }
        Err(WaitError::TimedOut) => write_response(wire, secure, &status(GATEWAY_TIMEOUT)),
        Err(WaitError::Stopped) => write_response(wire, secure, &status(UNAVAILABLE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_protocol::ErrorCode;

    #[test]
    fn upload_timeout_and_stopped_map_to_gateway_timeout_and_unavailable() {
        let mut timed_out = Vec::new();
        write_upload_answer(&mut timed_out, false, Err(WaitError::TimedOut));
        assert!(String::from_utf8_lossy(&timed_out).starts_with("HTTP/1.1 504"));

        let mut stopped = Vec::new();
        write_upload_answer(&mut stopped, false, Err(WaitError::Stopped));
        assert!(String::from_utf8_lossy(&stopped).starts_with("HTTP/1.1 503"));

        let mut refused = Vec::new();
        write_upload_answer(
            &mut refused,
            false,
            Ok(Answer::failed(ErrorCode::Forbidden, "no")),
        );
        assert!(String::from_utf8_lossy(&refused).starts_with("HTTP/1.1 400"));
    }
}
