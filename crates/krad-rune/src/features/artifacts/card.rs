use crate::{
    ui::{
        glyphs::{Glyph, Mark},
        theme::wash,
        tokens::{icon, label, DIM, FG, SOFT},
    },
    State,
};
use krad_domain::{
    ArtifactId, ArtifactInfo, ArtifactTool, SavedArtifact, ShownOutput, ToolCall, ToolKind,
    ToolUseId, KRAD_TOOLS_SERVER,
};
use rune::{col, row, El, Tx};

pub(crate) const MARK: Mark = Mark::new(Glyph::Grid, "M2 3h12v10H2zM2 6h12");
const OPEN: &str = "Open";
const HEIGHT: f32 = 52.;
const WIDTH: f32 = 360.;

fn saves_artifacts(call: &ToolCall) -> bool {
    if call.kind != ToolKind::Other {
        return false;
    }
    let tool = ArtifactTool::called(&call.name).or_else(|| {
        if call.summary == KRAD_TOOLS_SERVER || call.summary.is_empty() {
            if let Some(tool) = ArtifactTool::named(&call.name) {
                return Some(tool);
            }
        }
        let mut words = call
            .name
            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
        if !words.clone().any(|word| word == KRAD_TOOLS_SERVER) {
            return None;
        }
        words.find_map(ArtifactTool::named)
    });
    matches!(tool, Some(ArtifactTool::Create | ArtifactTool::Update))
}

pub(crate) fn saved(call: &ToolCall, output: Option<&ShownOutput>) -> Option<ArtifactInfo> {
    let output = output?;
    if output.failure.is_some() || !saves_artifacts(call) {
        return None;
    }
    let SavedArtifact(info) = output.text.parse().ok()?;
    Some(info)
}

pub(crate) fn card_key(message: usize, id: &ToolUseId, artifact: ArtifactId) -> String {
    format!("artifact-card-{message}-{}-{artifact}", id.as_str())
}

pub(crate) fn card(message: usize, id: &ToolUseId, info: &ArtifactInfo) -> El {
    let artifact = info.id;
    row()
        .key(card_key(message, id, artifact))
        .label(format!("Open {}", info.title))
        .role("button")
        .focusable(true)
        .press_on_return()
        .h(HEIGHT)
        .w_full()
        .max_w(WIDTH)
        .px(14.)
        .gap(12.)
        .radius(10.)
        .center_y()
        .border(1., wash().alpha(0.1))
        .hover_fill(wash().alpha(0.05))
        .child(icon(MARK, 18., SOFT))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .child(label(info.title.as_str(), 14., FG).truncate())
                .child(label(format!("Version {}", info.latest), 12., DIM)),
        )
        .child(label(OPEN, 13., SOFT))
        .on_press(move |s: &mut State, tx: &mut Tx| s.home.open_artifact(artifact, tx))
}
