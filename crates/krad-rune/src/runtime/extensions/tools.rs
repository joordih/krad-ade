use super::lifecycle::slot_key;
use super::{in_background, Host, SlotKey, Work, World, NOT_CONNECTED};
use futures::executor::block_on;
use krad_domain::agents_api::{
    extension_tool_name, Caller, ErrorCode, ExtensionToolAnswer, ExtensionToolEffect,
    ExtensionToolInfo, ExtensionToolOutcome, Request, Response, ToolCatalog,
};
use krad_domain::{CodeTools, EnvironmentName, ExtensionTools, SessionId, TerminalId};
use krad_extensions::api::manifest::{ExtensionManifest, ToolContribution, ToolEffect};
use krad_extensions::api::protocol::{
    CallTool, CallToolParams, CallToolResult, ToolContent, ToolOutcome,
};
use krad_extensions::program::ProgramConnection;
use krad_runtime::{BusReply, Delegated};
use std::collections::HashSet;
use std::path::PathBuf;

const TOOLS_OFF: &str = "Extension tools are turned off in Settings";
const UNKNOWN_TOOL: &str = "No enabled extension offers the tool";
const NO_ENVIRONMENT: &str = "The agent's environment is not open";
const NOT_A_TOOL_CALL: &str = "Not an extension tool call";
const STOPPED: &str = "The extension stopped before it answered";
const CONTENT_SEPARATOR: &str = "\n";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ToolSettings {
    pub(crate) code: CodeTools,
    pub(crate) extensions: ExtensionTools,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SessionPlace {
    pub(crate) session: Option<SessionId>,
    pub(crate) panes: Vec<TerminalId>,
    pub(crate) root: PathBuf,
}

#[derive(Default)]
pub(super) struct Tools {
    settings: Option<ToolSettings>,
    asked: Vec<Delegated>,
}

impl Tools {
    pub(super) fn is_quiet(&self) -> bool {
        self.asked.is_empty()
    }

    pub(super) const fn are_settled(&self) -> bool {
        self.settings.is_some()
    }

    pub(super) const fn set(&mut self, settings: ToolSettings) {
        self.settings = Some(settings);
    }

    pub(super) fn ask(&mut self, asked: Delegated) {
        self.asked.push(asked);
    }
}

pub(super) struct ToolCall {
    params: CallToolParams,
    reply: Option<BusReply>,
}

impl ToolCall {
    pub(super) fn refuse(self, reason: &str) {
        self.answer(Response::error(ErrorCode::Failed, reason));
    }

    pub(super) fn run(mut self, connection: ProgramConnection, tools: &Tools) {
        if !tools
            .settings
            .is_some_and(|settings| settings.extensions == ExtensionTools::On)
        {
            self.answer(Response::error(ErrorCode::Forbidden, TOOLS_OFF));
            return;
        }
        in_background(move || {
            if self.reply.take_if(|reply| reply.is_canceled()).is_some() {
                return;
            }
            let response = match block_on(connection.request::<CallTool>(&self.params)) {
                Ok(result) => Response::ExtensionTool(answer_of(result)),
                Err(error) => Response::error(ErrorCode::Failed, error.to_string()),
            };
            self.answer(response);
        });
    }

    fn answer(mut self, response: Response) {
        if let Some(reply) = self.reply.take() {
            respond(reply, response);
        }
    }
}

impl Drop for ToolCall {
    fn drop(&mut self) {
        if let Some(reply) = self.reply.take() {
            respond(reply, Response::error(ErrorCode::Failed, STOPPED));
        }
    }
}

fn respond(reply: BusReply, response: Response) {
    in_background(move || {
        if reply.send(response).is_err() {
            tracing::debug!("the runtime stopped before an agent's tool request was answered");
        }
    });
}

fn answer_of(result: CallToolResult) -> ExtensionToolAnswer {
    let lines = result.content.into_iter().map(|content| match content {
        ToolContent::Text { text } => text,
    });
    ExtensionToolAnswer {
        text: lines.collect::<Vec<_>>().join(CONTENT_SEPARATOR),
        outcome: match result.outcome {
            ToolOutcome::Done => ExtensionToolOutcome::Done,
            ToolOutcome::Failed => ExtensionToolOutcome::Failed,
        },
    }
}

struct Offered<'a> {
    name: String,
    manifest: &'a ExtensionManifest,
    tool: &'a ToolContribution,
}

impl Offered<'_> {
    fn info(&self) -> ExtensionToolInfo {
        ExtensionToolInfo {
            name: self.name.clone(),
            extension: self.manifest.name.clone(),
            description: self.tool.description.clone(),
            input_schema: self.tool.input_schema.clone(),
            effect: match self.tool.effect {
                ToolEffect::ReadOnly => ExtensionToolEffect::ReadOnly,
                ToolEffect::Destructive => ExtensionToolEffect::Destructive,
            },
        }
    }
}

fn offered<'a>(manifests: impl Iterator<Item = &'a ExtensionManifest>) -> Vec<Offered<'a>> {
    let mut names = HashSet::new();
    manifests
        .filter(|manifest| manifest.program.is_some())
        .flat_map(|manifest| {
            let tools = manifest.contributes.tools.iter();
            tools.map(move |tool| (manifest, tool))
        })
        .filter_map(|(manifest, tool)| {
            let name = extension_tool_name(manifest.id.as_ref(), tool.name.as_ref())
                .filter(|name| names.insert(name.clone()));
            if name.is_none() {
                tracing::debug!(extension = %manifest.id, tool = %tool.name, "extension tool name too long or taken");
            }
            Some(Offered {
                name: name?,
                manifest,
                tool,
            })
        })
        .collect()
}

fn environment_of(from: &Caller) -> Option<EnvironmentName> {
    let name = match from {
        Caller::Terminal(handle) => &handle.environment,
        Caller::Lead(handle) => &handle.environment,
        Caller::Git(_) | Caller::Client => return None,
    };
    Some(EnvironmentName::new(name.clone()))
}

fn root_of(world: &World, from: &Caller) -> Option<PathBuf> {
    let place = world.place(&environment_of(from)?)?;
    let mut sessions = place.sessions.iter();
    let session = match from {
        Caller::Terminal(handle) => {
            sessions.find(|session| session.panes.contains(&TerminalId(handle.terminal)))
        }
        Caller::Lead(handle) => {
            sessions.find(|session| session.session == Some(SessionId(handle.session)))
        }
        Caller::Git(_) | Caller::Client => None,
    };
    session.map(|session| session.root.clone())
}

type Refusal = (ErrorCode, &'static str);

impl Host {
    pub(super) fn answer_tools(&mut self) {
        let is_loaded = self.is_loaded();
        let Some(settings) = self.tools.settings.filter(|_| is_loaded) else {
            return;
        };
        for asked in std::mem::take(&mut self.tools.asked) {
            if asked.reply.is_canceled() {
                continue;
            }
            let Delegated {
                from,
                request,
                reply,
            } = asked;
            match request {
                Request::Tools => respond(reply, Response::Tools(self.tool_catalog(settings))),
                Request::ExtensionTool { .. } if self.world.places.is_empty() => {
                    self.tools.asked.push(Delegated {
                        from,
                        request,
                        reply,
                    });
                }
                request => match self.tool_call(settings, &from, request) {
                    Ok((key, params)) => {
                        let reply = Some(reply);
                        self.hand_over(key, Work::Tool(ToolCall { params, reply }));
                    }
                    Err((code, reason)) => respond(reply, Response::error(code, reason)),
                },
            }
        }
    }

    fn tool_catalog(&self, settings: ToolSettings) -> ToolCatalog {
        let tools = match settings.extensions {
            ExtensionTools::On => offered(self.manifests()),
            ExtensionTools::Off => Vec::new(),
        };
        ToolCatalog {
            code_tools: settings.code,
            extension_tools: tools.iter().map(Offered::info).collect(),
            ..ToolCatalog::default()
        }
    }

    fn tool_call(
        &self,
        settings: ToolSettings,
        from: &Caller,
        request: Request,
    ) -> Result<(SlotKey, CallToolParams), Refusal> {
        let Request::ExtensionTool { name, arguments } = request else {
            return Err((ErrorCode::BadRequest, NOT_A_TOOL_CALL));
        };
        if settings.extensions != ExtensionTools::On {
            return Err((ErrorCode::Forbidden, TOOLS_OFF));
        }
        let environment = environment_of(from)
            .filter(|name| self.world.place(name).is_some())
            .ok_or((ErrorCode::NotFound, NO_ENVIRONMENT))?;
        let (key, tool) = offered(self.manifests())
            .into_iter()
            .find(|offered| offered.name == name)
            .and_then(|offered| {
                let key = slot_key(offered.manifest, Some(&environment))?;
                Some((key, offered.tool.name.clone()))
            })
            .ok_or((ErrorCode::NotFound, UNKNOWN_TOOL))?;
        if !self.can_run(&key) {
            return Err((ErrorCode::Failed, NOT_CONNECTED));
        }
        let params = CallToolParams {
            tool,
            arguments,
            root: root_of(&self.world, from),
        };
        Ok((key, params))
    }
}
