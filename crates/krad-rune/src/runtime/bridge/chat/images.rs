use super::super::{lookup, Bridge, Request, Update};
use crate::{
    features::chat::{Model, Offer, Seat},
    runtime::chat::commands as chat_commands,
};
use futures::{FutureExt, StreamExt as _};
use krad_client::{Feeds, InProcess, RuntimeClient};
use krad_domain::{ChatImage, EnvironmentData, ImageFormat, Mention, Prompt};
use krad_protocol::{AgentRef, ChatCommand, EventKind, Feed, PastedImage, ProblemScope};
use std::{collections::VecDeque, fs, io::Read as _, path::Path};

pub(crate) const MAX_IMAGES: usize = 8;
const MAX_IMAGE_BYTES: u64 = 16 * BYTES_PER_MEGABYTE;
const BYTES_PER_MEGABYTE: u64 = 1024 * 1024;
const BATCH: usize = 512;
const NOT_AN_IMAGE: &str = "Only PNG, JPEG, GIF and WebP images can be attached.";
const NO_CLIPBOARD_IMAGE: &str = "The clipboard holds no image.";
const UNAVAILABLE: &str = "Runtime unavailable";
const EMPTY_PROMPT: &str = "Enter a message before sending.";
const STOPPED: &str = "The runtime stopped while attaching images.";

#[derive(Debug, Default)]
pub(in crate::runtime::bridge) struct Attached {
    images: Vec<ChatImage>,
    waiting: VecDeque<Waiting>,
    placed: Vec<(String, String)>,
    tickets: u64,
    first: Option<first::Submission>,
}

#[derive(Debug)]
pub(in crate::runtime::bridge) struct Waiting {
    ticket: u64,
    seat: Seat,
    pub(in crate::runtime::bridge) name: String,
    pub(in crate::runtime::bridge) number: Option<usize>,
}

fn too_many() -> String {
    format!("A message can carry up to {MAX_IMAGES} images.")
}

fn too_large() -> String {
    format!(
        "Images larger than {} MB cannot be attached.",
        MAX_IMAGE_BYTES / BYTES_PER_MEGABYTE
    )
}

fn checked(format: ImageFormat, bytes: Vec<u8>) -> Result<PastedImage, String> {
    if u64::try_from(bytes.len()).map_or(true, |len| len > MAX_IMAGE_BYTES) {
        return Err(too_large());
    }
    Ok(PastedImage { format, bytes })
}

fn read_file(path: &Path) -> Result<PastedImage, String> {
    let format = ImageFormat::try_from(path).map_err(|_| NOT_AN_IMAGE.to_owned())?;
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err(NOT_AN_IMAGE.to_owned());
    }
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(MAX_IMAGE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|error| error.to_string())?;
    checked(format, bytes)
}

fn read(offer: Offer) -> Result<PastedImage, String> {
    match offer {
        Offer::Pasted(image) => checked(image.format, image.bytes),
        Offer::File(path) => read_file(&path),
        Offer::NoClipboardImage => Err(NO_CLIPBOARD_IMAGE.into()),
    }
}

fn attach(client: &InProcess, chat: AgentRef, offer: Offer) -> Result<(), String> {
    let image = read(offer)?;
    chat_commands::submit(client, ChatCommand::AttachImage { chat, image })
}

fn prompt(text: &str, images: Vec<ChatImage>) -> Result<Prompt, String> {
    let prompt = Prompt::new(text, images.into_iter().map(Mention::Image).collect());
    if prompt.is_empty() {
        return Err(EMPTY_PROMPT.into());
    }
    Ok(prompt)
}

pub(in crate::runtime::bridge) fn send(
    client: &InProcess,
    environments: &[EnvironmentData],
    chat: AgentRef,
    text: &str,
    images: Vec<ChatImage>,
) -> Result<(), String> {
    let prompt = prompt(text, images)?;
    let env = lookup(environments, &chat)?;
    chat_commands::open(client, env, chat.terminal)?;
    chat_commands::submit(client, ChatCommand::Send { chat, prompt })
}

fn heard(event: EventKind) -> Option<Update> {
    match event {
        EventKind::ChatImageAttached { chat, image } => Some(Update::ImageAttached(chat, image)),
        EventKind::Problem(problem) => match problem.scope {
            ProblemScope::Chat { chat } => Some(Update::AttachFailed(chat, None, problem.message)),
            _ => None,
        },
        _ => None,
    }
}

pub(in crate::runtime::bridge) enum Job {
    Send(AgentRef, String, Vec<ChatImage>),
    Attach(AgentRef, Box<Offer>, u64),
}

impl Job {
    pub(in crate::runtime::bridge) fn run(
        self,
        client: &InProcess,
        environments: &[EnvironmentData],
        emit: impl Fn(Update),
    ) {
        match self {
            Self::Send(chat, text, images) => {
                let result = send(client, environments, chat.clone(), &text, images);
                emit(Update::Delivered(chat, result));
            }
            Self::Attach(chat, offer, ticket) => {
                if let Err(error) = attach(client, chat.clone(), *offer) {
                    emit(Update::AttachFailed(chat, Some(ticket), error));
                }
            }
        }
    }
}

pub(in crate::runtime::bridge) struct Watch {
    feed: Feeds,
}

impl Watch {
    pub(in crate::runtime::bridge) fn start(client: &InProcess) -> Self {
        Self {
            feed: client.subscribe(None),
        }
    }

    pub(in crate::runtime::bridge) fn poll(&mut self) -> Result<Vec<Update>, String> {
        let mut heard_now = Vec::new();
        for _ in 0..BATCH {
            match self.feed.next().now_or_never() {
                None => break,
                Some(None) => return Err(STOPPED.into()),
                Some(Some(Feed::Snapshot(_))) => {}
                Some(Some(Feed::Event(event))) => heard_now.extend(heard(event.kind)),
            }
        }
        Ok(heard_now)
    }
}

impl Bridge {
    pub(in crate::runtime::bridge) fn offer_images(
        &mut self,
        offers: Vec<Offer>,
        held: usize,
        (chat, seat): (&AgentRef, Seat),
    ) {
        for offer in offers {
            if held + self.attaching(chat) >= MAX_IMAGES {
                self.errors.insert(chat.clone(), too_many());
                return;
            }
            if !self.offer_image(offer, None, (chat, seat)) {
                return;
            }
        }
    }

    fn offer_image(
        &mut self,
        offer: Offer,
        number: Option<usize>,
        (chat, seat): (&AgentRef, Seat),
    ) -> bool {
        if !self.images_supported {
            return false;
        }
        let attached = self.attached.entry(chat.clone()).or_default();
        let ticket = attached.tickets;
        let name = offer.name();
        let job = Job::Attach(chat.clone(), Box::new(offer), ticket);
        let is_sent = self
            .link
            .as_ref()
            .is_some_and(|link| link.send.send(Request::Images(job)).is_ok());
        if !is_sent {
            self.errors.insert(chat.clone(), UNAVAILABLE.into());
            return false;
        }
        attached.tickets += 1;
        attached.waiting.push_back(Waiting {
            ticket,
            seat,
            name,
            number,
        });
        self.errors.remove(chat);
        true
    }

    pub(in crate::runtime::bridge) fn image_attached(
        &mut self,
        model: &mut Model,
        chat: &AgentRef,
        image: ChatImage,
    ) {
        let Some(attached) = self.attached.get_mut(chat) else {
            return;
        };
        let Some(waiting) = attached.waiting.pop_front() else {
            return;
        };
        let id = image.path.to_string_lossy().into_owned();
        attached.images.push(image);
        if waiting.seat == Seat::Subagent {
            attached.placed.push((id, waiting.name));
            return;
        }
        self.draft_of(model, chat)
            .place_picture(waiting.number, &id, &waiting.name);
    }

    pub(in crate::runtime::bridge) fn attach_failed(
        &mut self,
        model: &mut Model,
        chat: &AgentRef,
        ticket: Option<u64>,
        error: String,
    ) {
        let Some(attached) = self.attached.get_mut(chat) else {
            return;
        };
        let at = ticket.map_or(Some(0), |ticket| {
            attached
                .waiting
                .iter()
                .position(|waiting| waiting.ticket == ticket)
        });
        let Some(failed) = at.and_then(|at| attached.waiting.remove(at)) else {
            return;
        };
        if let Some(number) = failed.number {
            self.draft_of(model, chat).drop_picture(number);
        }
        self.errors.insert(chat.clone(), error);
    }

    pub(in crate::runtime::bridge) fn images_to_send(
        &self,
        chat: &AgentRef,
        pictures: &[String],
    ) -> Option<Vec<ChatImage>> {
        (self.attaching(chat) == 0).then(|| self.shown_images(chat, pictures))
    }

    pub(in crate::runtime::bridge) fn images_delivered(&mut self, chat: &AgentRef, accepted: bool) {
        if let Some(attached) = self.attached.get_mut(chat).filter(|_| accepted) {
            attached.images.clear();
        }
    }

    pub(in crate::runtime::bridge) fn take_placed(
        &mut self,
        chat: &AgentRef,
    ) -> Vec<(String, String)> {
        self.attached
            .get_mut(chat)
            .map_or_else(Vec::new, |attached| std::mem::take(&mut attached.placed))
    }

    pub(in crate::runtime::bridge) fn forget_images(&mut self, chat: &AgentRef, sent: &[String]) {
        if let Some(attached) = self.attached.get_mut(chat) {
            attached
                .images
                .retain(|image| !sent.iter().any(|id| image.path == Path::new(id)));
        }
    }

    pub(in crate::runtime::bridge) fn images_offline(&mut self) {
        self.images_supported = false;
        for attached in self.attached.values_mut() {
            attached.waiting.clear();
            attached.first = None;
        }
    }

    pub(in crate::runtime::bridge) fn attaching(&self, chat: &AgentRef) -> usize {
        self.attached
            .get(chat)
            .map_or(0, |attached| attached.waiting.len())
    }

    pub(in crate::runtime::bridge) fn shown_images(
        &self,
        chat: &AgentRef,
        pictures: &[String],
    ) -> Vec<ChatImage> {
        let images = self
            .attached
            .get(chat)
            .map_or(&[][..], |attached| &attached.images);
        pictures
            .iter()
            .filter_map(|id| images.iter().find(|image| image.path == Path::new(id)))
            .cloned()
            .collect()
    }
}

#[cfg(debug_assertions)]
impl Bridge {
    pub(crate) fn snapshot_images(&mut self, model: &mut Model, images: Vec<(&str, ChatImage)>) {
        let Some(chat) = self.active.clone() else {
            return;
        };
        self.images_supported = true;
        for (name, image) in images {
            model.place_picture(None, &image.path.to_string_lossy(), name);
            let attached = self.attached.entry(chat.clone()).or_default();
            attached.images.push(image);
        }
    }
}

#[cfg(test)]
mod tests;

mod initial_submit;
use initial_submit as first;
