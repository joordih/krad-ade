use super::{
    conversation::{BUBBLE, PROMPT_WIDTH},
    pictures,
    start::split_history,
    Model,
};
use crate::{
    runtime::chat::feed::SharedChat,
    ui::tokens::{button, ink, label, DIM, FG, SOFT},
    State,
};
use krad_domain::{AnswerPart, ChatImage, ChatMessage, Mention, Prompt, RewindPoint, RewindScope};
use rune::{col, row, text_input, El, Key, KeyEvent, Mods, TextEdit, TextStyle, Tx};

pub(crate) const FIELD: &str = "message-edit";
const MIN_HEIGHT: f32 = 62.;
const PADDING: f32 = 10.;
const MAX_HEIGHT: f32 = 240.;
const BUTTON_HEIGHT: f32 = 26.;
const FILES_CHANGED: &str = "The agent changed files after this message.";
const RESTORE_FILES: &str = "Restore files too";
const KEEP_FILES: &str = "Keep files";
const SENDING: &str = "Sending…";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Stage {
    #[default]
    Writing,
    AskingFiles,
    Sent,
    Cutting,
}

pub(crate) struct Editing {
    point: RewindPoint,
    draft: TextEdit,
    images: Vec<ChatImage>,
    unnamed: Vec<Mention>,
    quoted: String,
    original: String,
    len: usize,
    pub(crate) stage: Stage,
}

impl Editing {
    fn new(message: &ChatMessage, len: usize) -> Option<Self> {
        let point = message.rewind.clone()?;
        let question = split_history(&message.text).map_or(&*message.text, |(_, text)| text);
        let quoted = message.text[..message.text.len() - question.len()].to_owned();
        let mut draft = TextEdit::new(question);
        let mut images = Vec::new();
        let mut unnamed = Vec::new();
        for mention in &message.mentions {
            let Mention::Image(image) = mention else {
                unnamed.push(mention.clone());
                continue;
            };
            let id = images.len().to_string();
            images.push(image.clone());
            if !pictures::fill(&mut draft, images.len(), &id) {
                unnamed.push(mention.clone());
            }
        }
        Some(Self {
            point,
            draft,
            images,
            unnamed,
            quoted,
            original: message.text.clone(),
            len,
            stage: Stage::default(),
        })
    }

    pub(crate) fn is_at(&self, message: &ChatMessage) -> bool {
        message.rewind.as_ref() == Some(&self.point)
    }

    pub(crate) fn place(&self, chat: &SharedChat) -> Option<usize> {
        let messages = &chat.tail.messages;
        (0..messages.len()).find(|local| self.is_at(&messages[*local]))
    }

    pub(crate) fn text(&self) -> String {
        pictures::outgoing(&self.draft)
    }

    pub(crate) fn prompt(&self, text: &str) -> Option<Prompt> {
        let named = pictures::ids(&self.draft)
            .into_iter()
            .filter_map(|id| self.images.get(id.parse::<usize>().ok()?))
            .cloned()
            .map(Mention::Image);
        let mentions: Vec<Mention> = named.chain(self.unnamed.iter().cloned()).collect();
        if text.trim().is_empty() && mentions.is_empty() {
            return None;
        }
        Some(Prompt::new(&format!("{}{text}", self.quoted), mentions))
    }

    fn is_sent(&self) -> bool {
        matches!(self.stage, Stage::Sent | Stage::Cutting)
    }
}

pub(crate) fn allows_edits(chat: &SharedChat) -> bool {
    chat.state.harness.rewinds()
        && !chat.state.working
        && chat.asks.is_empty()
        && chat.state.queued.is_empty()
}

pub(crate) fn changed_files_after(chat: &SharedChat, index: usize) -> bool {
    let messages = &chat.tail.messages;
    ((index + 1).saturating_sub(chat.tail.from)..messages.len())
        .flat_map(|local| &messages[local].parts)
        .any(|part| matches!(part, AnswerPart::Tool(call) if !call.edits.is_empty()))
}

impl Model {
    pub(crate) fn begin_edit(&mut self, message: &ChatMessage, len: usize, tx: &mut Tx) {
        self.editing = Editing::new(message, len);
        if self.editing.is_some() {
            tx.focus(FIELD, false);
        }
    }

    pub(crate) fn follow_edit(&mut self, chat: &SharedChat, refused: bool) -> bool {
        let Some(editing) = self.editing.as_mut().filter(|editing| editing.is_sent()) else {
            return false;
        };
        let is_cut = editing
            .place(chat)
            .is_none_or(|local| chat.tail.messages[local].text != editing.original);
        if is_cut || chat.tail.len < editing.len {
            self.editing = None;
            return true;
        }
        let failed = refused || chat.state.problem.is_some();
        editing.stage = match (editing.stage, chat.state.working) {
            (Stage::Sent, _) if refused => Stage::Writing,
            (Stage::Sent, true) => Stage::Cutting,
            (Stage::Cutting, false) if failed => Stage::Writing,
            (Stage::Cutting, false) => {
                self.editing = None;
                return true;
            }
            _ => return false,
        };
        true
    }
}

fn keyboard(s: &mut State, event: &KeyEvent) -> bool {
    if event.key == Key::Escape {
        s.home.chat.editing = None;
        return true;
    }
    if event.key != Key::Enter || event.mods != Mods::default() {
        return false;
    }
    s.home.resend(None);
    true
}

fn choice(title: &'static str, color: u32, press: impl Fn(&mut State) + 'static) -> El {
    button(title)
        .key(format!("{FIELD}-{title}"))
        .h(BUTTON_HEIGHT)
        .px(8.)
        .press_on_return()
        .child(label(title, 13., color))
        .on_press(press)
}

fn controls(stage: Stage) -> El {
    let bar = row().gap(4.).center_y();
    let resend =
        |title, color, scope| choice(title, color, move |s: &mut State| s.home.resend(scope));
    let bar = match stage {
        Stage::Writing => bar.child(resend("Send", FG, None)),
        Stage::AskingFiles => bar
            .child(resend(
                RESTORE_FILES,
                FG,
                Some(RewindScope::ConversationAndFiles),
            ))
            .child(resend(KEEP_FILES, FG, Some(RewindScope::Conversation))),
        Stage::Sent | Stage::Cutting => bar.child(label(SENDING, 13., DIM)),
    };
    bar.child(choice("Cancel", SOFT, |s: &mut State| {
        s.home.chat.editing = None;
    }))
}

pub(super) fn view(editing: &Editing) -> El {
    let input = crate::ui::field::growing(
        pictures::field(text_input(
            &editing.draft,
            TextStyle::new(14., 400.).lh(20.),
        ))
        .key(FIELD)
        .label("Edit message")
        .read_only(editing.is_sent())
        .on_edit_opt(|s: &mut State| s.home.chat.editing.as_mut().map(|edit| &mut edit.draft))
        .on_input_key(|s: &mut State, event, _| keyboard(s, event))
        .color(ink(FG))
        .px(14.)
        .pb(PADDING),
        MIN_HEIGHT,
        PADDING,
    )
    .max_h(MAX_HEIGHT)
    .radius(10.)
    .fill(ink(BUBBLE));
    let mut body = col()
        .w_full()
        .max_w(PROMPT_WIDTH)
        .gap(6.)
        .items_end()
        .child(input);
    if editing.stage == Stage::AskingFiles {
        body = body.child(label(FILES_CHANGED, 13., SOFT).wrap());
    }
    row()
        .w_full()
        .child(rune::spacer())
        .child(body.child(controls(editing.stage)))
}

#[cfg(test)]
#[path = "../../../tests/flows/chat_editing.rs"]
mod tests;
