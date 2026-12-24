use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::ops::{Deref, DerefMut};

const REDACTED: &str = "[REDACTED]";

#[derive(Clone, PartialEq, Eq, Default)]
pub struct Redacted<T>(T);

impl<T> Redacted<T> {
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> Deref for Redacted<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> DerefMut for Redacted<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl<T> fmt::Debug for Redacted<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(REDACTED)
    }
}

impl<T: Serialize> Serialize for Redacted<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Redacted<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_client_protocol_schema::v1;
    use serde_json::json;
    use std::path::PathBuf;

    fn stdio_server() -> v1::McpServer {
        let mut server =
            v1::McpServerStdio::new("filesystem", PathBuf::from("/path/to/mcp-server"));
        server.args = vec!["--stdio".to_owned()];
        server.env = vec![v1::EnvVariable::new("API_KEY", "secret123")];
        v1::McpServer::Stdio(server)
    }

    fn http_server() -> v1::McpServer {
        v1::McpServer::Http(v1::McpServerHttp::new(
            "api-server",
            "https://api.example.com/mcp",
        ))
    }

    #[test]
    fn wrapped_servers_keep_their_wire_shape_and_hide_their_secrets() {
        let servers = vec![Redacted::new(stdio_server()), Redacted::new(http_server())];
        assert_eq!(
            serde_json::to_value(&servers).ok(),
            Some(json!([
                {"name": "filesystem", "command": "/path/to/mcp-server", "args": ["--stdio"], "env": [{"name": "API_KEY", "value": "secret123"}]},
                {"type": "http", "name": "api-server", "url": "https://api.example.com/mcp", "headers": []}
            ]))
        );
        assert!(!format!("{servers:?}").contains("secret123"));
    }

    #[test]
    fn a_secret_value_never_shows_in_debug_output() {
        let variable = v1::EnvVariable::new("API_KEY", "secret123");
        assert!(!format!("{:?}", Redacted::new(variable)).contains("secret123"));
        let header = v1::HttpHeader::new("Authorization", "Bearer secret456");
        assert!(!format!("{:?}", Redacted::new(header)).contains("secret456"));
        assert!(!format!("{:?}", Redacted::new(stdio_server())).contains("secret123"));
        let mut request = v1::CreateTerminalRequest::new(v1::SessionId::new("s"), "env");
        request.env = vec![v1::EnvVariable::new("TOKEN", "secret789")];
        assert!(!format!("{:?}", Redacted::new(request)).contains("secret789"));
    }

    #[test]
    fn a_terminal_create_reads_its_wrapped_env() {
        let request: Redacted<v1::CreateTerminalRequest> = serde_json::from_value(json!({
            "sessionId": "s",
            "command": "sh",
            "env": [{"name": "TOKEN", "value": "hidden"}]
        }))
        .unwrap_or_else(|error| unreachable!("a valid terminal request: {error}"));
        assert_eq!(request.env[0].value, "hidden");
        assert!(!format!("{request:?}").contains("hidden"));
    }
}
