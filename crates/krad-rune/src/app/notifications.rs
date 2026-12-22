use crate::{runtime::attention_feed::format_location, shell::Model};
use chrono::Timelike;
use krad_domain::{AttentionSound, Circumstances, TimeOfDay, WindowFocus};
use krad_protocol::AttentionNotice;
use std::{collections::HashMap, sync::mpsc};

pub(crate) struct Delivery {
    pub(super) focused: bool,
    badge: u32,
    next: u64,
    posted: HashMap<String, AttentionNotice>,
    clicks: mpsc::Receiver<String>,
}

fn local_time() -> Option<TimeOfDay> {
    let now = chrono::Local::now();
    TimeOfDay::new(now.hour().try_into().ok()?, now.minute().try_into().ok()?).ok()
}

fn announcements(
    signals: &mut [crate::runtime::attention_feed::Signal],
    settings: krad_domain::AttentionSettings,
    focused: bool,
    clock: impl FnOnce() -> Option<TimeOfDay>,
) -> (Vec<AttentionNotice>, Option<AttentionSound>) {
    let mut notices = Vec::new();
    let now = signals.iter().any(|s| s.fresh).then(clock).flatten();
    let mut sound = None;
    for signal in signals {
        if !std::mem::take(&mut signal.fresh) {
            continue;
        }
        let circumstances = Circumstances {
            session: signal.session,
            window: if focused {
                WindowFocus::Foreground
            } else {
                WindowFocus::Background
            },
            now,
        };
        let notice = &signal.notice;
        sound = settings.sound(notice.kind, circumstances).or(sound);
        if settings.notifies(notice.kind, circumstances) {
            notices.push(notice.clone());
        }
    }
    (notices, sound)
}

impl Delivery {
    pub(super) fn new(wake: rune::Waker) -> Self {
        let (send, clicks) = mpsc::channel();
        rune_notify::prepare();
        rune_notify::on_click(move |click| {
            if send.send(click.id).is_ok() {
                wake();
            }
        });
        Self {
            focused: true,
            badge: 0,
            next: 0,
            posted: HashMap::new(),
            clicks,
        }
    }

    pub(super) fn poll(&mut self, home: &mut Model) -> bool {
        let inbox = &mut home.bridge.inbox;
        if self.badge != inbox.badge {
            self.badge = inbox.badge;
            let _ = rune::taskbar::set_app_badge((self.badge > 0).then_some(self.badge));
        }
        if std::mem::take(&mut inbox.changed)
            || (inbox.signals.is_empty() && !self.posted.is_empty())
        {
            self.posted.retain(|id, notice| {
                let active = inbox.signals.iter().any(|s| s.notice == *notice);
                if !active {
                    rune_notify::remove(&[id]);
                }
                active
            });
            let (notices, sound) =
                announcements(&mut inbox.signals, inbox.settings, self.focused, local_time);
            for notice in &notices {
                self.next += 1;
                let id = format!("krad-{}-{}", std::process::id(), self.next);
                let notification = rune_notify::Notification::new(&id, notice.kind.display_name())
                    .body(format_location(notice, home.profile_ready()))
                    .sound(false);
                if rune_notify::post(&notification) {
                    self.posted.insert(id, notice.clone());
                }
            }
            if let Some(tone) = sound {
                play(tone);
            }
        }
        let mut changed = false;
        while let Ok(id) = self.clicks.try_recv() {
            if let Some(notice) = self.posted.get(&id) {
                if let Some(item) = home
                    .bridge
                    .inbox
                    .items
                    .iter()
                    .find(|item| item.target == notice.target && item.kind == notice.kind)
                    .cloned()
                {
                    rune_notify::bring_to_front();
                    home.open_notice(&item);
                    changed = true;
                }
            }
        }
        changed
    }
}

#[cfg(target_os = "macos")]
fn play(sound: AttentionSound) {
    use std::process::{Command, Stdio};
    let name = match sound {
        AttentionSound::Silent => return,
        AttentionSound::Chime => "Glass",
        AttentionSound::Ping => "Ping",
        AttentionSound::Pop => "Pop",
        AttentionSound::Bell => "Submarine",
    };
    let _ = std::thread::Builder::new()
        .name("attention-sound".into())
        .spawn(move || {
            let _ = Command::new("/usr/bin/afplay")
                .arg(format!("/System/Library/Sounds/{name}.aiff"))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        });
}

#[cfg(not(target_os = "macos"))]
fn play(_: AttentionSound) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::attention_feed::Signal;
    use krad_domain::{
        AttentionKind, AttentionSettings, AttentionTarget, EnvironmentName, SessionAttention,
        SoundTiming, Switch, TerminalId, Timestamp,
    };

    #[test]
    fn only_new_background_events_notify_and_local_quiet_hours_span_midnight() {
        let notice = AttentionNotice {
            target: AttentionTarget::new(EnvironmentName::new("one".into()), TerminalId(1)),
            kind: AttentionKind::Permission,
            at: Timestamp::now(),
            title: String::new(),
        };
        let mut batch = [Signal {
            notice: notice.clone(),
            fresh: true,
            session: SessionAttention::Notify,
        }];
        let mut settings = AttentionSettings::default();
        settings.quiet_hours.switch = Switch::On;
        settings.rules.permissions.sound = AttentionSound::Ping;
        settings.sound_timing = SoundTiming::Always;
        let daytime = || TimeOfDay::new(8, 0).ok();
        assert_eq!(
            announcements(&mut batch, settings, false, daytime),
            (vec![notice], Some(AttentionSound::Ping))
        );
        assert_eq!(
            announcements(&mut batch, settings, false, daytime),
            (vec![], None)
        );
        batch[0].fresh = true;
        assert_eq!(
            announcements(&mut batch, settings, true, daytime),
            (vec![], Some(AttentionSound::Ping))
        );
        for hour in [22, 0, 7] {
            batch[0].fresh = true;
            assert_eq!(
                announcements(&mut batch, settings, false, || TimeOfDay::new(hour, 0).ok()),
                (vec![], None)
            );
        }
        batch[0].fresh = true;
        batch[0].session = SessionAttention::Muted;
        assert_eq!(
            announcements(&mut batch, settings, false, daytime),
            (vec![], None)
        );
    }
}
