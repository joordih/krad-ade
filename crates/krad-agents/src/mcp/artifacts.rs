use krad_domain::{
    ArtifactChange, ArtifactFiles, ArtifactId, ArtifactTitle, ArtifactTool, ArtifactVersion,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{Bus, OUTSIDE_KRAD};
use crate::cli::{render_artifact, render_saved};
use crate::protocol::{Request, Response};

const CREATE_DESCRIPTION: &str = "Create an artifact: a small web page the user opens beside this chat, such as a dashboard, a diagram, a mockup or an interactive explanation. Give its text files, with index.html as the page that opens. The page has no internet access: put every script, style and image it needs in the files, or inline as SVG or data URLs, and never link to a CDN. It cannot reach this computer or keep data between visits. Use it when a page explains more than text, not for ordinary answers or for files of the project.";
const UPDATE_DESCRIPTION: &str = "Save a new version of an artifact of this chat. Give only the files that change, each one in full; the rest stay as they were. The user's open page shows the new version, and earlier versions stay available.";
const READ_DESCRIPTION: &str = "Read the files of an artifact of this chat: its latest version, or the one named. Read it before updating when its files are no longer in the conversation.";
const FILES_DESCRIPTION: &str =
    "Text files by relative path, such as {\"index.html\": \"<!doctype html>...\", \"js/chart.js\": \"...\"}";
const ID_DESCRIPTION: &str = "The artifact's number";

#[derive(Deserialize)]
struct CreateArguments {
    title: ArtifactTitle,
    files: ArtifactFiles,
}

#[derive(Deserialize)]
struct ReadArguments {
    artifact: ArtifactId,
    #[serde(default)]
    version: Option<ArtifactVersion>,
}

fn files_schema() -> Value {
    json!({
        "type": "object",
        "description": FILES_DESCRIPTION,
        "additionalProperties": {"type": "string"},
    })
}

pub(super) fn artifact_schemas() -> [Value; 3] {
    let id = json!({"type": "integer", "minimum": 1, "description": ID_DESCRIPTION});
    [
        json!({
            "name": ArtifactTool::Create.name(),
            "description": CREATE_DESCRIPTION,
            "inputSchema": {"type": "object", "properties": {
                "title": {"type": "string", "description": "A short name the user recognises"},
                "files": files_schema(),
            }, "required": ["title", "files"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false},
        }),
        json!({
            "name": ArtifactTool::Update.name(),
            "description": UPDATE_DESCRIPTION,
            "inputSchema": {"type": "object", "properties": {
                "artifact": id,
                "title": {"type": "string", "description": "A new title; leave it out to keep the current one"},
                "files": files_schema(),
                "remove": {"type": "array", "items": {"type": "string"}, "description": "Paths of files to leave out of the new version"},
            }, "required": ["artifact"]},
            "annotations": {"readOnlyHint": false, "destructiveHint": false},
        }),
        json!({
            "name": ArtifactTool::Read.name(),
            "description": READ_DESCRIPTION,
            "inputSchema": {"type": "object", "properties": {
                "artifact": id,
                "version": {"type": "integer", "minimum": 1, "description": "Leave it out for the latest version"},
            }, "required": ["artifact"]},
            "annotations": {"readOnlyHint": true, "destructiveHint": false},
        }),
    ]
}

pub(super) fn artifact_request(name: &str, given: Value) -> Option<Result<Request, String>> {
    let request = match ArtifactTool::named(name)? {
        ArtifactTool::Create => {
            serde_json::from_value(given).map(|create: CreateArguments| Request::CreateArtifact {
                title: create.title,
                files: create.files,
            })
        }
        ArtifactTool::Update => {
            serde_json::from_value::<ArtifactChange>(given).map(Request::UpdateArtifact)
        }
        ArtifactTool::Read => {
            serde_json::from_value(given).map(|read: ReadArguments| Request::ReadArtifact {
                artifact: read.artifact,
                version: read.version,
            })
        }
    };
    Some(request.map_err(|error| error.to_string()))
}

pub(super) fn run_artifact(bus: &impl Bus, request: Request) -> (String, bool) {
    match bus.ask(request) {
        Ok(Response::ArtifactSaved(info)) => (render_saved(&info), false),
        Ok(Response::Artifact(content)) => (render_artifact(&content), false),
        Ok(Response::Error(error)) => (error.message, true),
        Err(message) => (message, true),
        Ok(_) => (OUTSIDE_KRAD.to_owned(), true),
    }
}
