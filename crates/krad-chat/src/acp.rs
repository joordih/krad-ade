mod auth;
mod chat;
mod client_side;
mod config;
mod connection;
mod elicitation;
mod ids;
mod lenient;
mod managed;
mod meta;
mod methods;
mod package;
mod paths;
mod prompt;
mod rpc;
mod secrets;
mod setup;

pub use auth::AcpAuthInfo;
pub(crate) use chat::one_off::{
    delete_with, list_with, logout_with, offers_with, status_with, with_agent,
};
pub(crate) use chat::spawn_acp;
pub use chat::{acp_agent_env, AcpConfig, AcpWanted, MissingSecret, Variables};
pub use client_side::OpenBuffers;
pub use managed::{install_managed_adapter, managed_adapter_program, managed_adapter_update_due};
pub use package::{acp_package_state, install_acp_package, AcpPackageError};
