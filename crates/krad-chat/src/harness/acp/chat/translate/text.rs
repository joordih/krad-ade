use agent_client_protocol_schema::v1::{
    ContentBlock, EmbeddedResourceResource, ResourceLink, SessionId, ToolCallContent,
};

const TEXT_BLOCK_SEPARATOR: &str = "\n";
const IMAGE_LABEL: &str = "Image";
const AUDIO_LABEL: &str = "Audio";
const BINARY_LABEL: &str = "Binary resource";
const MIN_FENCE: usize = 3;
const FENCE_CHAR: char = '`';
const ESCAPE_CHAR: char = '\\';
const ESCAPED_LABELS: [char; 3] = ['\\', '[', ']'];
const PERCENT: char = '%';
const HEX_DIGITS: &[u8; 16] = b"0123456789ABCDEF";
const NIBBLE_SHIFT: u8 = 4;
const LOW_NIBBLE: u8 = 0x0F;

pub(super) fn content_text(
    content: &[ToolCallContent],
    session_label: &dyn Fn(&SessionId) -> String,
) -> Option<String> {
    let mut texts: Vec<String> = Vec::new();
    for entry in content {
        match entry {
            ToolCallContent::Content(block) => {
                if let Some(text) = message_text(&block.content) {
                    texts.push(text);
                }
            }
            ToolCallContent::Session(reference) => {
                texts.push(session_label(&reference.session_id));
            }
            _ => {}
        }
    }
    if texts.is_empty() {
        return None;
    }
    Some(texts.join(TEXT_BLOCK_SEPARATOR))
}

fn escape_label(label: &str) -> String {
    let mut escaped = String::with_capacity(label.len());
    for ch in label.chars() {
        if ESCAPED_LABELS.contains(&ch) {
            escaped.push(ESCAPE_CHAR);
        }
        escaped.push(ch);
    }
    escaped
}

fn escape_uri(uri: &str) -> String {
    let mut escaped = String::with_capacity(uri.len());
    for ch in uri.chars() {
        if ch.is_whitespace() || matches!(ch, '(' | ')' | '<' | '>') {
            let mut buffer = [0_u8; 4];
            for byte in ch.encode_utf8(&mut buffer).bytes() {
                escaped.push(PERCENT);
                escaped.push(char::from(HEX_DIGITS[usize::from(byte >> NIBBLE_SHIFT)]));
                escaped.push(char::from(HEX_DIGITS[usize::from(byte & LOW_NIBBLE)]));
            }
        } else {
            escaped.push(ch);
        }
    }
    escaped
}

fn resource_link(link: &ResourceLink) -> String {
    let label = link
        .title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
        .unwrap_or(&link.name);
    format!("[{}]({})", escape_label(label), escape_uri(&link.uri))
}

fn media_label(kind: &str, mime: &str, uri: Option<&str>) -> String {
    let label = escape_label(&format!("{kind} ({mime})"));
    match uri.map(str::trim).filter(|uri| !uri.is_empty()) {
        Some(uri) => format!("[{label}]({})", escape_uri(uri)),
        None => format!("[{label}]"),
    }
}

fn binary_label(blob: &agent_client_protocol_schema::v1::BlobResourceContents) -> String {
    let label = blob
        .mime_type
        .as_deref()
        .map(str::trim)
        .filter(|mime| !mime.is_empty())
        .map_or_else(
            || BINARY_LABEL.to_owned(),
            |mime| format!("{BINARY_LABEL} ({mime})"),
        );
    let label = escape_label(&label);
    let uri = blob.uri.trim();
    if uri.is_empty() {
        format!("[{label}]")
    } else {
        format!("[{label}]({})", escape_uri(uri))
    }
}

fn fence_for(text: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for ch in text.chars() {
        if ch == FENCE_CHAR {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    FENCE_CHAR.to_string().repeat((longest + 1).max(MIN_FENCE))
}

fn fenced_resource(text: &str) -> String {
    let fence = fence_for(text);
    format!("\n{fence}\n{text}\n{fence}\n")
}

pub(crate) fn message_text(content: &ContentBlock) -> Option<String> {
    match content {
        ContentBlock::Text(text) => Some(text.text.clone()),
        ContentBlock::Image(image) => Some(media_label(
            IMAGE_LABEL,
            &image.mime_type,
            image.uri.as_deref(),
        )),
        ContentBlock::Audio(audio) => Some(media_label(AUDIO_LABEL, &audio.mime_type, None)),
        ContentBlock::ResourceLink(link) => Some(resource_link(link)),
        ContentBlock::Resource(resource) => match &resource.resource {
            EmbeddedResourceResource::TextResourceContents(text) => {
                Some(fenced_resource(&text.text))
            }
            EmbeddedResourceResource::BlobResourceContents(blob) => Some(binary_label(blob)),
            _ => None,
        },
        _ => None,
    }
}
