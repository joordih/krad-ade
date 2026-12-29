use krad_chat::{AcpEvent, Catalog, ChatEvent, LiveEvent, ResumeRefused, Rewound, ToolAsk};
use krad_domain::{AskVerdict, ChatEntry, ChatMessage, ModelOffer, Speaker};
use krad_protocol::{AgentRef, ChatAsk, ChatAskId, EventKind, UsageNews};

use super::chat::{Batch, Chat};
use super::{acp, cloud};
use super::{checkpoints, ensure_live, hand_over, ChatEffect, ChatWork, Chats};

enum Outcome {
    Applied,
    Asked,
    Retry(Batch, ChatEvent),
}

fn split_refusal(event: LiveEvent) -> (LiveEvent, Option<ResumeRefused>) {
    match event {
        LiveEvent::Refused(refused) => (
            LiveEvent::Chat(ChatEvent::Error(refused.to_string())),
            Some(refused),
        ),
        event => (event, None),
    }
}

impl Chats {
    pub(crate) fn hear(&mut self, work: &mut ChatWork<'_>) {
        let heard: Vec<_> = self.heard.try_iter().collect();
        let mut touched: Vec<AgentRef> = Vec::new();
        for heard in heard {
            let Some(chat) = self.open.get_mut(&heard.chat) else {
                continue;
            };
            if chat.generation != heard.generation {
                continue;
            }
            let ask = ChatAskId(self.next_ask);
            match hear_one(chat, heard.event, ask, work) {
                Outcome::Applied => {}
                Outcome::Asked => self.next_ask += 1,
                Outcome::Retry(batch, failure) => {
                    self.next_generation += 1;
                    retry(
                        chat,
                        (&self.queue, self.next_generation),
                        batch,
                        failure,
                        work,
                    );
                }
            }
            if !touched.contains(&heard.chat) {
                touched.push(heard.chat);
            }
        }
        for id in touched {
            self.flush(&id, work);
        }
    }
}

fn retry(
    chat: &mut Chat,
    (queue, generation): (&super::queue::ChatQueue, u64),
    batch: Batch,
    failure: ChatEvent,
    work: &mut ChatWork<'_>,
) {
    if ensure_live(chat, queue, generation, work) {
        hand_over(chat, batch);
        return;
    }
    chat.closes_turn(true);
    if chat.cancel_asks(work.outbox, true) {
        work.effects.push(ChatEffect::ReconcileAsks {
            chat: chat.id.clone(),
        });
    }
    chat.fold(&ChatEntry::Event(failure), work.outbox);
}

fn hear_one(chat: &mut Chat, event: LiveEvent, ask: ChatAskId, work: &mut ChatWork<'_>) -> Outcome {
    let (event, refused) = split_refusal(event);
    if let Some((batch, failure)) = cloud::reattaches(chat, &event, work) {
        return Outcome::Retry(batch, failure);
    }
    match event {
        LiveEvent::Ready(catalog) => ready(chat, catalog, work),
        LiveEvent::Acp(event) => acp_heard(chat, event, work),
        LiveEvent::Rewound(outcome) => rewound(chat, outcome, work.outbox),
        LiveEvent::Notice(notice) => chat.notices.push(notice),
        LiveEvent::Titled(title) => work.effects.push(ChatEffect::Titled {
            chat: chat.id.clone(),
            title,
        }),
        LiveEvent::UserMessage(text) => {
            chat.fold(
                &ChatEntry::User {
                    text,
                    preset: chat.harness,
                    model: None,
                    images: Vec::new(),
                },
                work.outbox,
            );
        }
        LiveEvent::ReplayEnded => {
            if chat.is_importing() {
                chat.finish_import(work.outbox);
            } else {
                chat.fold(&ChatEntry::Event(ChatEvent::Done), work.outbox);
            }
        }
        LiveEvent::Ask(held) => {
            let kind = held.kind.clone();
            if let Some(old) = chat
                .pending_answers
                .iter()
                .find_map(|(id, pending)| pending.ask.same_request(&held).then_some(*id))
            {
                chat.pending_answers.remove(&old);
            }
            work.outbox.push(EventKind::ChatAsk(ChatAsk {
                chat: chat.id.clone(),
                ask,
                kind: kind.clone(),
                can_allow_always: held.can_allow_always(),
            }));
            work.effects.push(ChatEffect::RaiseAsk {
                chat: chat.id.clone(),
                ask,
                kind: kind.attention(),
            });
            chat.asks.insert(ask, *held);
            return Outcome::Asked;
        }
        LiveEvent::Withdrawn(ask) => {
            if withdrawn(chat, &ask, work.outbox) {
                work.effects.push(ChatEffect::ReconcileAsks {
                    chat: chat.id.clone(),
                });
            }
        }
        LiveEvent::Answered { ask, outcome } => {
            chat.confirm_answer(&ask, outcome, work.outbox);
        }
        LiveEvent::Spent(report) => {
            let report = Chats::spent(chat, report);
            work.outbox.push(EventKind::ChatSpent {
                chat: chat.id.clone(),
                report: report.clone(),
            });
            work.effects.push(ChatEffect::Spent {
                chat: chat.id.clone(),
                report,
            });
        }
        LiveEvent::Usage(usage) => usage_heard(chat, UsageNews::Read { usage }, work),
        LiveEvent::Limit(alert) => {
            if let Some(alert) = alert {
                super::quota::heard(chat, alert);
            }
            usage_heard(chat, UsageNews::Alert { alert }, work);
        }
        LiveEvent::Refused(_) => {}
        LiveEvent::Chat(event) => return hear_chat(chat, event, refused, work),
    }
    Outcome::Applied
}

fn withdrawn(chat: &mut Chat, ask: &ToolAsk, outbox: &mut Vec<EventKind>) -> bool {
    let Some(found) = chat
        .asks
        .iter()
        .find_map(|(id, held)| held.same_request(ask).then_some(*id))
    else {
        return false;
    };
    let Some(held) = chat.asks.remove(&found) else {
        return false;
    };
    chat.dismissed_asks.remove(&found);
    chat.fold(
        &ChatEntry::Asked(held.kind.outcome(AskVerdict::Cancelled)),
        outbox,
    );
    outbox.push(EventKind::ChatAskSettled {
        chat: chat.id.clone(),
        ask: found,
    });
    true
}

fn drop_rewind(chat: &mut Chat, event: &ChatEvent) {
    if let ChatEvent::Error(error) = event {
        if chat.rewinding.take().is_some() {
            chat.problem = Some(error.clone());
        }
    }
}

fn hear_chat(
    chat: &mut Chat,
    event: ChatEvent,
    refused: Option<ResumeRefused>,
    work: &mut ChatWork<'_>,
) -> Outcome {
    match event {
        ChatEvent::Session(resume) => chat.session_reported(resume),
        ChatEvent::Model(model) => chat.model = Some(model),
        ChatEvent::PermissionMode(mode) => chat.choices.permission_mode = Some(mode),
        ChatEvent::ContextTokens(tokens) => chat.context.tokens = Some(tokens),
        ChatEvent::ContextWindow(window) => chat.context.window = Some(window),
        ChatEvent::ContextSources(sources) => chat.context.sources = sources,
        ChatEvent::TurnStarted => {
            if chat.opens_turn() {
                chat.fold(&ChatEntry::Event(ChatEvent::TurnStarted), work.outbox);
            }
        }
        event @ (ChatEvent::Done | ChatEvent::Error(_)) => {
            if chat.is_importing() {
                if let ChatEvent::Error(error) = event {
                    chat.fail_import(error, work.outbox);
                    return Outcome::Applied;
                }
            }
            if let Some(batch) = refused.and_then(|refused| chat.retries(&refused, work.outbox)) {
                return Outcome::Retry(batch, event);
            }
            let event = chat.settle_stop(event);
            let failed = matches!(&event, ChatEvent::Error(_));
            let ended = chat.live().is_none();
            if chat.closes_turn(ended) {
                if ended {
                    drop_rewind(chat, &event);
                }
                if ended {
                    chat.resolve_pending_answers(work.outbox);
                }
                if chat.cancel_asks(work.outbox, ended) {
                    work.effects.push(ChatEffect::ReconcileAsks {
                        chat: chat.id.clone(),
                    });
                }
                chat.fold(&ChatEntry::Event(event), work.outbox);
                super::quota::turn_ended(chat, failed, work);
            } else if let ChatEvent::Error(error) = event {
                chat.problem = Some(error);
            }
        }
        ChatEvent::Prompted(point) => {
            checkpoints::prompted(chat, &point, work);
            chat.fold(&ChatEntry::Event(ChatEvent::Prompted(point)), work.outbox);
        }
        event => chat.fold(&ChatEntry::Event(event), work.outbox),
    }
    Outcome::Applied
}

fn prompts_before(messages: &[ChatMessage], index: usize) -> usize {
    messages
        .iter()
        .take(index)
        .filter(|message| message.speaker == Speaker::User)
        .count()
}

fn rewound(
    chat: &mut Chat,
    outcome: Result<Rewound, krad_chat::RewindError>,
    outbox: &mut Vec<EventKind>,
) {
    let Some(rewinding) = chat.rewinding.take() else {
        return;
    };
    chat.end_work();
    match outcome {
        Err(error) => {
            chat.problem = Some(error.to_string());
            return;
        }
        Ok(Rewound::Restart(session)) => {
            chat.session = session;
            chat.retire_live(outbox);
        }
        Ok(Rewound::InPlace) => {}
    }
    if let Some(transcript) = &chat.transcript {
        transcript.cut(prompts_before(&chat.messages, rewinding.index));
    }
    chat.cut(rewinding.index, outbox);
    chat.problem = None;
    chat.outbox.push_front(rewinding.prompt);
}

fn ready(chat: &mut Chat, catalog: Catalog, work: &mut ChatWork<'_>) {
    chat.offered = catalog.commands;
    chat.account = catalog.subscription;
    if let Some(acp) = chat.acp.as_mut() {
        acp.opened();
    }
    keep_models(chat, catalog.models, work);
}

fn acp_heard(chat: &mut Chat, event: AcpEvent, work: &mut ChatWork<'_>) {
    if let AcpEvent::Titled { request, outcome } = event {
        if let Ok(title) = outcome {
            work.effects.push(ChatEffect::AcpTitled {
                chat: chat.id.clone(),
                request,
                title,
            });
        }
        return;
    }
    let auth = match &event {
        AcpEvent::AuthStatus { status, can_logout } => Some((status.clone(), *can_logout)),
        _ => None,
    };
    let Some(acp) = chat.acp.as_mut() else {
        return;
    };
    let models = matches!(event, AcpEvent::Models(_));
    let mode_reported = matches!(event, AcpEvent::Modes(_));
    let early = acp.reported(event);
    if let Some(mode) = acp.mode().filter(|_| mode_reported && early.is_empty()) {
        if let Some(permission) = mode.permission() {
            chat.choices.permission_mode = Some(permission);
        }
        work.effects.push(ChatEffect::AcpModeRuns {
            chat: chat.id.clone(),
            mode: mode.clone(),
        });
    }
    let offered = models.then(|| acp.models());
    if let Some(live) = chat.live() {
        for choice in early {
            acp::tell(live, choice);
        }
    }
    if let Some(offered) = offered {
        keep_models(chat, offered, work);
    }
    if let Some((status, can_logout)) = auth {
        if let Some(agent) = chat.harness.acp_agent() {
            work.effects.push(super::ChatEffect::AcpAuth {
                host: chat.place.host.clone(),
                agent,
                status,
                can_logout,
            });
        }
    }
}

fn keep_models(chat: &Chat, models: Vec<ModelOffer>, work: &mut ChatWork<'_>) {
    work.effects.push(ChatEffect::Models {
        host: chat.place.host.clone(),
        harness: chat.harness,
        models,
    });
}

fn usage_heard(chat: &Chat, news: UsageNews, work: &mut ChatWork<'_>) {
    work.effects.push(ChatEffect::Usage {
        host: chat.place.host.clone(),
        harness: chat.harness.adapted_harness(),
        news,
    });
}
