use std::sync::mpsc::Sender;
use std::time::Duration;

use cef::rc::Rc as _;
use cef::{
    App, BrowserProcessHandler, CefString, CommandLine, ImplApp, ImplBrowserProcessHandler,
    ImplCommandLine, SchemeRegistrar, WrapApp, WrapBrowserProcessHandler, wrap_app,
    wrap_browser_process_handler,
};

use crate::run::Event;
use crate::{note, scheme};

const STRIPPED: &[&str] = &[
    "remote-debugging-port",
    "remote-debugging-pipe",
    "load-extension",
    "disable-web-security",
    "no-sandbox",
    "disable-gpu-sandbox",
    "single-process",
    "in-process-gpu",
    "no-zygote",
    "gpu-launcher",
    "renderer-cmd-prefix",
    "utility-cmd-prefix",
    "browser-subprocess-path",
    "allow-file-access-from-files",
    "user-data-dir",
    "disable-site-isolation-trials",
    "proxy-server",
    "host-resolver-rules",
    "ignore-certificate-errors",
    "js-flags",
    "enable-features",
];

const SWITCHES: &[&str] = &[
    "disable-extensions",
    "disable-component-extensions-with-background-pages",
    "disable-component-update",
    "disable-background-networking",
    "disable-client-side-phishing-detection",
    "disable-sync",
    "disable-field-trial-config",
    "disable-variations-seed-fetch",
    "no-startup-window",
    "noerrdialogs",
    "use-mock-keychain",
];

const NO_UPDATES: &str = "url-source=http://127.0.0.1:9/";

const DISABLED_FEATURES: &[&str] = &[
    "MediaRouter",
    "DialMediaRouteProvider",
    "CastMediaRouteProvider",
    "WebRtcHideLocalIpsWithMdns",
    "ConnectionAllowlists",
    "AutofillServerCommunication",
    "NetworkTimeServiceQuerying",
    "OptimizationHints",
    "OptimizationHintsFetching",
    "OnDeviceModelService",
    "OptimizationGuideModelExecution",
    "Translate",
];

wrap_browser_process_handler! {
    struct Pump {
        events: Sender<Event>,
    }
    impl BrowserProcessHandler {
        fn on_schedule_message_pump_work(&self, delay_ms: i64) {
            let delay = Duration::from_millis(u64::try_from(delay_ms).unwrap_or_default());
            if self.events.send(Event::Pump(delay)).is_err() {
                note("CEF asked for work after the engine stopped");
            }
        }
    }
}

wrap_app! {
    pub struct EngineApp {
        events: Sender<Event>,
    }
    impl App {
        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            scheme::register(registrar);
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(Pump::new(self.events.clone()))
        }

        fn on_before_command_line_processing(
            &self,
            process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            let Some(cmd) = command_line else { return };
            if !process_type.is_none_or(|p| p.to_string().is_empty()) {
                return;
            }
            for name in STRIPPED {
                cmd.remove_switch(Some(&CefString::from(*name)));
            }
            for name in SWITCHES {
                cmd.append_switch(Some(&CefString::from(*name)));
            }
            cmd.append_switch_with_value(
                Some(&CefString::from("component-updater")),
                Some(&CefString::from(NO_UPDATES)),
            );
            cmd.append_switch_with_value(
                Some(&CefString::from("disable-features")),
                Some(&CefString::from(DISABLED_FEATURES.join(",").as_str())),
            );
        }
    }
}
