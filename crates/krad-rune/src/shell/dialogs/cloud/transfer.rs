use super::{
    action, caption, menu_surface, palette, row, spacer, El, Load, Menu, Model, Outcome, State, Tx,
    CANCEL, CLOSE, HIDE, INK, MARGIN, MUTED, SELECTED, WIDTH,
};
use crate::runtime::bridge::cloud::transfer::{Destination, Mode, Opened, Question};
use krad_domain::CloudRunnerId;
use krad_protocol::PatchAnswer;
use rune::ScrollSpec;
use std::sync::mpsc::{channel, Receiver};

const MOVE_NOTICE:&str="Move this session and its chat history to the runner. Future messages will run there. You can decide separately whether to include local changes.";
const CREATE_NOTICE:&str="Clone the Git remote on this runner and start a new session. You can decide separately whether to include local changes.";
const WAITING: &str =
    "Preparing the session… Check Cloud transfer status in the palette if you hide this window.";
const CANCEL_KEY: &str = "cloud-transfer-cancel";
const CLOSE_KEY: &str = "cloud-transfer-close";
const HIDE_KEY: &str = "cloud-transfer-hide";

fn button_key(label: &'static str) -> &'static str {
    match label {
        CANCEL => CANCEL_KEY,
        CLOSE => CLOSE_KEY,
        HIDE => HIDE_KEY,
        _ => label,
    }
}

const STATUS: &str = "Cloud transfer status";
const LEAVE: &str = "Leave changes here";
const BRING: &str = "Include changes";

#[derive(Default)]
pub(in crate::shell) struct Panel {
    destination: Option<Destination>,
    result: Load<Opened>,
    incoming: Option<Receiver<Question>>,
    question: Option<Question>,
}

impl Mode {
    fn title(self) -> &'static str {
        match self {
            Self::Move => "Send session to cloud",
            Self::Create => "New cloud session",
        }
    }
}

impl Destination {
    fn mode(&self) -> Mode {
        if self.source.is_some() {
            Mode::Move
        } else {
            Mode::Create
        }
    }
}

impl Model {
    pub(in crate::shell) fn dismiss_transfer(&mut self) {
        if let Some(reply) = self.transfer.question.take() {
            let _ = reply.send(PatchAnswer::Cancel);
        }
        self.menu = Menu::Closed;
    }

    pub(in crate::shell) fn moving_session(&self, session: Option<krad_domain::SessionId>) -> bool {
        self.transferring()
            && self.transfer.destination.as_ref().is_some_and(|t| {
                t.source
                    .as_ref()
                    .is_some_and(|(id, ..)| Some(*id) == session)
                    && self
                        .environment()
                        .is_some_and(|e| e.id == t.environment.as_str())
            })
    }

    pub(in crate::shell) fn transferring(&self) -> bool {
        matches!(self.transfer.result, Load::Pending(_))
    }

    fn destination(&self, mode: Mode, runner: CloudRunnerId) -> Option<Destination> {
        if self.bridge.read_only() || !self.bridge.connected() {
            return None;
        }
        let (env, group) = self.local_project()?;
        let runner = self
            .bridge
            .cloud_runners()
            .iter()
            .find(|r| r.id == runner)?;
        let source = match mode {
            Mode::Create => None,
            Mode::Move => {
                let session = self.tab_session()?;
                if session.placement.is_some() || session.panes.iter().any(|p| p.cloud) {
                    return None;
                }
                Some((
                    session.id?,
                    session.title.clone(),
                    session.panes.iter().map(|p| p.id).collect(),
                ))
            }
        };
        Some(Destination {
            environment: krad_domain::EnvironmentName::new(env.id.clone()),
            group: group.id?,
            root: group.root.clone(),
            runner: runner.clone(),
            source,
        })
    }

    pub(super) fn transfer_controls(&self, palette: &mut palette::Model) {
        if !matches!(self.transfer.result, Load::Idle) {
            let label = if self.transfer.question.is_some() {
                "Choose whether to include changes"
            } else {
                "Most recent transfer"
            };
            palette.add_control(STATUS, label, "", Outcome::TransferStatus);
        }
        if self.transferring() || matches!(self.cloud.result, Load::Pending(_)) {
            return;
        }
        if self.bridge.connected() && !self.bridge.read_only() {
            palette.add_control(
                "Cloud runners",
                "Add or check the servers your sessions can run on",
                "",
                Outcome::CloudRunners,
            );
        }
        for runner in self.bridge.cloud_runners() {
            for mode in [Mode::Create, Mode::Move] {
                if self.destination(mode, runner.id).is_some() {
                    palette.add_control(
                        &format!("{} · {}", mode.title(), runner.name.as_str()),
                        &runner.destination.to_string(),
                        "",
                        Outcome::Transfer(mode, runner.id),
                    );
                }
            }
        }
    }

    pub(in crate::shell) fn open_transfer(&mut self, mode: Mode, id: CloudRunnerId, tx: &mut Tx) {
        if self.transferring() || matches!(self.cloud.result, Load::Pending(_)) {
            return;
        }
        let Some(target) = self.destination(mode, id) else {
            return;
        };
        self.transfer = Panel {
            destination: Some(target),
            ..Panel::default()
        };
        self.menu = Menu::Transfer;
        tx.focus(CANCEL_KEY, false);
    }

    fn confirm_transfer(&mut self, tx: &mut Tx) {
        if self.menu != Menu::Transfer || !matches!(self.transfer.result, Load::Idle) {
            return;
        }
        let Some(target) = self.transfer.destination.as_ref() else {
            return;
        };
        if self.destination(target.mode(), target.runner.id).as_ref() != Some(target) {
            self.transfer.result = Load::Failed("Selection changed. Reopen the command.".into());
            tx.focus(CLOSE_KEY, false);
            return;
        }
        let (send, answers) = channel();
        self.transfer.incoming = Some(answers);
        self.transfer.result = self.bridge.transfer(target.clone(), send);
        tx.focus(
            if self.transferring() {
                HIDE_KEY
            } else {
                CLOSE_KEY
            },
            false,
        );
    }

    pub(in crate::shell) fn poll_transfer(&mut self, tx: &mut Tx) -> bool {
        if let Some(question) = self
            .transfer
            .incoming
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            self.transfer.question = Some(question);
            if self.menu == Menu::Transfer {
                tx.focus(CANCEL_KEY, false);
            }
            return true;
        }
        if !self.transfer.result.poll(tx) {
            return false;
        }
        self.transfer.question = None;
        self.transfer.incoming = None;
        let visible = self.menu == Menu::Transfer;
        if visible {
            tx.focus(CLOSE_KEY, false);
        }
        let (Some(target), Load::Ready(report), Load::Ready(profile)) = (
            &self.transfer.destination,
            &self.transfer.result,
            &mut self.profile,
        ) else {
            return true;
        };
        let Some((env, group, index)) = install(profile, target, &report.session) else {
            self.transfer.result =
                Load::Failed("The session is ready. Reload the workspace to see it.".into());
            return true;
        };
        if visible && env == profile.active && self.group == group {
            let warning = report.warning.is_some();
            self.open_in_group(group, index);
            if warning {
                self.menu = Menu::Transfer;
                tx.focus(CLOSE_KEY, false);
            }
        }
        true
    }
}

fn install(
    profile: &mut crate::runtime::profile::Profile,
    target: &Destination,
    session: &crate::runtime::profile::Session,
) -> Option<(usize, usize, usize)> {
    let (env, data) = profile
        .environments
        .iter_mut()
        .enumerate()
        .find(|(_, e)| e.id == target.environment.as_str())?;
    let (group, g) = data
        .groups
        .iter_mut()
        .enumerate()
        .find(|(_, g)| g.id == Some(target.group) && g.root == target.root)?;
    let index = if let Some(index) = g.sessions.iter().position(|s| s.id == session.id) {
        g.sessions[index] = session.clone();
        index
    } else {
        g.sessions.push(session.clone());
        g.sessions.len() - 1
    };
    Some((env, group, index))
}

fn answer(label: &'static str, choice: PatchAnswer) -> El {
    action(label)
        .key(button_key(label))
        .press_on_return()
        .on_press(move |s: &mut State, tx: &mut Tx| {
            if let Some(reply) = s.home.transfer.question.take() {
                let _ = reply.send(choice);
                tx.focus(HIDE_KEY, false);
            }
        })
}

pub(in crate::shell) fn view(m: &Model, width: f32, height: f32) -> El {
    let panel = &m.transfer;
    let Some(target) = &panel.destination else {
        return row();
    };
    let title = target.mode().title();
    let w = WIDTH.min((width - 2. * MARGIN).max(0.));
    let mut surface = menu_surface()
        .key("transfer-dialog")
        .role("dialog")
        .label(title)
        .absolute((width - w) / 2., MARGIN)
        .w(w)
        .max_h((height - 2. * MARGIN).max(0.))
        .scroll(ScrollSpec::default())
        .padding(MARGIN)
        .gap(10.)
        .child(caption(title, INK).wrap())
        .child(
            caption(
                &format!(
                    "{} · {}",
                    target.runner.name.as_str(),
                    target.runner.destination
                ),
                INK,
            )
            .wrap(),
        )
        .child(caption(&target.root.to_string_lossy(), MUTED).wrap());
    if let Some((_, name, _)) = &target.source {
        surface = surface.child(caption(name, INK).wrap());
    }
    if panel.question.is_some() {
        let notice = "Include uncommitted changes? This can send new, untracked files to the runner. Check for private data first.";
        let choices = row()
            .gap(4.)
            .flex_wrap()
            .child(answer(CANCEL, PatchAnswer::Cancel))
            .child(answer(LEAVE, PatchAnswer::Leave))
            .child(answer(BRING, PatchAnswer::Bring));
        return surface.child(caption(notice, INK).wrap()).child(choices);
    }
    let (message, button) = match &panel.result {
        Load::Idle if target.source.is_some() => (MOVE_NOTICE, CANCEL),
        Load::Idle => (CREATE_NOTICE, CANCEL),
        Load::Pending(_) => (WAITING, HIDE),
        Load::Failed(message) => (message.as_str(), CLOSE),
        Load::Ready(report) => (
            report.warning.as_deref().unwrap_or("Cloud session ready."),
            CLOSE,
        ),
    };
    let mut actions = row().gap(6.).child(spacer()).child(
        action(button)
            .key(button_key(button))
            .press_on_return()
            .on_press(|s: &mut State| s.home.menu = Menu::Closed),
    );
    if matches!(panel.result, Load::Idle) {
        actions = actions.child(
            action(title)
                .press_on_return()
                .fill(crate::ui::theme::color(SELECTED))
                .on_press(|s: &mut State, tx: &mut Tx| s.home.confirm_transfer(tx)),
        );
    }
    surface
        .child(caption(message, MUTED).wrap().selectable(true))
        .child(actions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        features::palette::TestProject,
        runtime::bridge::Bridge,
        shell::{commands, workspace::tests::git, Profile},
        test_support::press,
        WINDOW,
    };
    use krad_domain::{EnvironmentData, EnvironmentName, RuntimeState, SessionSpec, Settings};
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    use std::time::{Duration, Instant};
    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn wait(rt: &mut Runtime<State>, done: impl Fn(&Model) -> bool) -> TestResult {
        let start = Instant::now();
        loop {
            rt.update(|s, tx| {
                s.home.poll(tx);
            });
            rt.frame(0.01);
            if done(&rt.state.home) {
                return Ok(());
            }
            if start.elapsed() > Duration::from_secs(10) {
                if let Load::Failed(message) = &rt.state.home.transfer.result {
                    return Err(message.clone().into());
                }
                return Err("transfer timed out".into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn app(dir: &TestProject) -> TestResult<Runtime<State>> {
        let root = dir.0.join("project").canonicalize()?;
        git(&root, &["init", "-q"])?;
        git(&root, &["add", "file.txt"])?;
        git(&root, &["commit", "-qm", "initial"])?;
        let mut settings = Settings::default();
        settings
            .cloud
            .add("Build".parse()?, "build.invalid".parse()?);
        settings
            .cloud
            .add("Studio".parse()?, "studio.invalid".parse()?);
        std::fs::write(dir.0.join("settings.json"), serde_json::to_vec(&settings)?)?;
        let mut env = EnvironmentData::empty(EnvironmentName::new("office".into()));
        let group = env.add_group(root, None);
        env.enter_sessions();
        env.new_session(Some(group), SessionSpec::default());
        std::fs::write(
            krad_store::LayoutFile::State.path_in(&dir.0),
            serde_json::to_vec(&RuntimeState {
                environments: vec![env.clone()],
                ..Default::default()
            })?,
        )?;
        let mut state = State::default();
        state.home.profile = Load::Ready(Profile {
            environments: vec![env.into()],
            ..Profile::default()
        });
        state.home.open_in_group(0, 0);
        state.home.bridge =
            Bridge::for_connection(crate::runtime::connection::connect_in(&dir.0)?.ok_or("busy")?)?;
        let mut rt = Runtime::new(state, crate::view, WINDOW, Env::new(true, 1.));
        rt.set_strict_keys(true);
        rt.set_system_reduced_motion(true);
        rt.frame(0.);
        wait(&mut rt, |m| m.bridge.cloud_runners().len() == 2)?;
        Ok(rt)
    }

    fn choose(rt: &mut Runtime<State>, mode: Mode) -> TestResult {
        rt.update(commands::open_palette);
        rt.frame(0.);
        for key in [Key::Text(format!("{} · Studio", mode.title())), Key::Enter] {
            rt.key(KeyEvent {
                key,
                mods: Mods::NONE,
            });
            rt.frame(0.01);
        }
        assert!(rt.find("transfer-dialog").is_some());
        let selected = rt
            .state
            .home
            .transfer
            .destination
            .as_ref()
            .ok_or("selection")?;
        assert_eq!(selected.runner.name.as_str(), "Studio");
        assert_eq!(selected.mode(), mode);
        Ok(())
    }

    #[test]
    fn cloud_transfer_cancels_before_connecting_and_reports_missing_remote() -> TestResult {
        let dir = TestProject::new("cloud-local", &["project/file.txt"])?;
        let mut rt = app(&dir)?;
        choose(&mut rt, Mode::Move)?;
        press(&mut rt, CANCEL_KEY);
        assert!(matches!(rt.state.home.transfer.result, Load::Idle));
        choose(&mut rt, Mode::Create)?;
        press(&mut rt, Mode::Create.title());
        wait(
            &mut rt,
            |m| matches!(&m.transfer.result,Load::Failed(e) if e.contains("Git remote")),
        )?;
        assert!(rt.find(CLOSE_KEY).is_some());
        Ok(())
    }

    #[test]
    fn cancelling_cloud_patch_keeps_the_session_and_untracked_files_local() -> TestResult {
        let dir = TestProject::new("cloud-patch", &["project/file.txt"])?;
        let mut rt = app(&dir)?;
        let root = dir.0.join("project");
        let file = krad_store::LayoutFile::State.path_in(&dir.0);
        let original = std::fs::read(&file)?;
        git(&root, &["remote", "add", "origin", "../local-origin"])?;
        std::fs::write(root.join("new.txt"), "local only")?;
        for (mode, outside) in [
            (Mode::Create, false),
            (Mode::Move, false),
            (Mode::Create, true),
        ] {
            choose(&mut rt, mode)?;
            press(&mut rt, mode.title());
            wait(&mut rt, |m| m.transfer.question.is_some())?;
            assert!(rt.find(BRING).is_some());
            assert!(rt.find(LEAVE).is_some());
            if outside {
                rt.pointer_down(5., 80.);
                rt.pointer_up(5., 80.);
                rt.frame(0.01);
                assert!(rt.find("transfer-dialog").is_none());
            } else if mode == Mode::Move {
                rt.update(|s, tx| {
                    assert!(crate::on_key(
                        s,
                        &KeyEvent {
                            key: Key::Escape,
                            mods: Mods::NONE
                        },
                        tx
                    ));
                });
                rt.frame(0.01);
                assert!(rt.find("transfer-dialog").is_none());
            } else {
                press(&mut rt, CANCEL_KEY);
            }
            wait(
                &mut rt,
                |m| matches!(&m.transfer.result,Load::Failed(e) if e.contains("cancelled")),
            )?;
            if mode == Mode::Create && !outside {
                press(&mut rt, CLOSE_KEY);
            }
        }
        drop(rt);
        assert_eq!(std::fs::read(file)?, original);
        assert_eq!(std::fs::read_to_string(root.join("new.txt"))?, "local only");
        Ok(())
    }

    #[test]
    fn cloud_confirmation_preserves_the_session_and_selects_its_live_chat() -> TestResult {
        let dir = TestProject::new("cloud-opened", &["project/file.txt"])?;
        let mut rt = app(&dir)?;
        choose(&mut rt, Mode::Move)?;
        let target = rt
            .state
            .home
            .transfer
            .destination
            .as_ref()
            .ok_or("target")?
            .clone();
        let mut session = rt.state.home.tab_session().ok_or("session")?.clone();
        session.placement = Some(krad_domain::CloudPlacement {
            runner: target.runner.id,
            repo_dir: "/provider/repo".into(),
            worktree: "/provider/tree".into(),
            branch: "krad/topic".into(),
            origin: None,
        });
        let id = krad_domain::TerminalId(7);
        session.panes.push(crate::runtime::profile::Pane {
            id,
            title: "Remote chat".into(),
            kind: krad_domain::NodeKind::Chat,
            cloud: true,
            text_scale: krad_domain::TextScale::default(),
            lines: std::sync::Arc::default(),
            file: None,
            transcript: None,
            extension: None,
        });
        session.last_chat = Some(id);
        let initial = rt.state.home.group().ok_or("project")?.sessions.len();
        let (send, result) = channel();
        send.send(Ok(Opened {
            session,
            warning: None,
        }))
        .map_err(|_| "reply dropped")?;
        rt.update(|s, tx| {
            s.home.transfer.result = Load::Pending(result);
            assert!(s.home.poll_transfer(tx));
        });
        assert_eq!(
            rt.state.home.group().ok_or("project")?.sessions.len(),
            initial
        );
        assert_eq!(rt.state.home.chat_key().ok_or("chat")?.terminal, id);
        assert!(matches!(rt.state.home.menu, Menu::Closed));
        assert!(rt
            .state
            .home
            .destination(Mode::Move, target.runner.id)
            .is_none());
        Ok(())
    }
}
