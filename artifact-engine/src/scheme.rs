use cef::rc::Rc as _;
use cef::sys::cef_scheme_options_t as Options;
use cef::{App, CefString, ImplApp, ImplSchemeRegistrar, SchemeRegistrar, WrapApp, wrap_app};

pub const SCHEME: &str = "krad-artifact";

pub fn register(registrar: Option<&mut SchemeRegistrar>) {
    let Some(registrar) = registrar else { return };
    let options = Options::CEF_SCHEME_OPTION_STANDARD as i32
        | Options::CEF_SCHEME_OPTION_DISPLAY_ISOLATED as i32
        | Options::CEF_SCHEME_OPTION_SECURE as i32
        | Options::CEF_SCHEME_OPTION_CORS_ENABLED as i32
        | Options::CEF_SCHEME_OPTION_FETCH_ENABLED as i32;
    registrar.add_custom_scheme(Some(&CefString::from(SCHEME)), options);
}

wrap_app! {
    pub struct HelperApp;
    impl App {
        fn on_register_custom_schemes(&self, registrar: Option<&mut SchemeRegistrar>) {
            register(registrar);
        }
    }
}
