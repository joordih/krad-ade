use super::Menu;
use crate::{
    features::chat::{start::Intent, viewer},
    features::palette::{self, Handlers, KeyAction, Outcome},
    Page, State,
};
use rune::{Cx, El, Key, KeyEvent, Tx};

const ATTENTION: char = 'a';

fn select(s: &mut State, outcome: Outcome, tx: &mut Tx) {
    if matches!(
        outcome,
        Outcome::ToggleAppearance
            | Outcome::ReloadWorkspace
            | Outcome::ToggleUsage
            | Outcome::CheckUpdates
            | Outcome::ToggleFps
            | Outcome::Extension(_)
            | Outcome::ToggleMinimap
            | Outcome::FindInChat
            | Outcome::TextSize(..)
            | Outcome::Archive
            | Outcome::RenameWorkspace
    ) {
        s.palette.cancel(tx);
    } else {
        s.palette.close();
    }
    let home = &mut s.home;
    match outcome {
        Outcome::OpenSession { group, session } => {
            home.open_in_group(group, session);
        }
        Outcome::Navigate(Page::Settings) => home.open_settings(s.palette.take_origin()),
        Outcome::Navigate(page) => home.choose_view(page, tx),
        Outcome::FindInTerminal(id) => home.find_terminal(id, tx),
        Outcome::RenameTerminal(id) => home.begin_tab_rename(id, tx),
        Outcome::CloseTerminal(id) => home.ask_close_shell(id, tx),
        Outcome::FindInChat => find_chat(s, tx),
        Outcome::FindInFiles => home.find_in_files(tx),
        Outcome::OpenFolder(action) => home.choose_folder(action, tx),
        Outcome::NewMachine(index) => home.choose_palette_machine(index, tx),
        Outcome::Agent => home.open_agent(tx),
        Outcome::Templates => home.open_templates(false, tx),
        Outcome::Issues => home.open_templates(true, tx),
        Outcome::RemoveWorktree => home.ask_remove_worktree(tx),
        Outcome::RemoveProject => home.ask_remove_project(tx),
        Outcome::CloseWorkspace => home.ask_close_workspace(tx),
        Outcome::RenameWorkspace => home.rename_workspace(tx),
        Outcome::Archive => home.open_archive(tx),
        Outcome::NewChat => home.new_chat(tx),
        Outcome::HatchKraddie => {
            if home.can_hatch() {
                if home.page != Page::Kraddie {
                    home.navigate(Page::Kraddie);
                }
                home.kraddies.hatch(tx);
            }
        }
        Outcome::History(step) => {
            super::navigation::go(s, step, tx);
        }
        Outcome::NextAttention => home.next_attention(),
        Outcome::Activation => home.open_activation(tx),
        Outcome::ReloadWorkspace => home.reload_workspace(),
        Outcome::Toolchain => home.open_toolchain(tx),
        Outcome::CloseViewer => {
            if home.page == Page::Editor {
                home.editor.close_viewer(&home.drafts);
            }
        }
        Outcome::ToggleUsage => home.toggle_usage(),
        Outcome::CheckUpdates => home.check_updates(),
        Outcome::Extension(index) => home.run_palette_extension(index),
        Outcome::ToggleFps => s.fps.toggle(),
        Outcome::ToggleMinimap => home.toggle_minimap(),
        Outcome::ToggleEditorPanel => home.editor.toggle_panel(),
        Outcome::ToggleAttention => home.toggle(Menu::Attention),
        Outcome::TextSize(step, id) => home.resize_text(step, id),
        Outcome::ToggleAppearance => home.bridge.toggle_appearance(home.display.system_dark()),
        Outcome::ToggleSidebar => home.toggle_projects(home.window_width),
        Outcome::ReviewChanges => home.review_changes(tx),
        Outcome::ToggleSidePanel => {
            home.toggle_side_panel(tx);
        }
        Outcome::Cloud(action) => home.open_cloud(action, tx),
        Outcome::Transfer(mode, id) => home.open_transfer(mode, id, tx),
        Outcome::CloudRunners => home.show_settings(super::SettingsPage::CloudRunners),
        Outcome::TransferStatus => home.menu = Menu::Transfer,
        Outcome::CloudStatus => home.menu = Menu::Cloud,
        Outcome::NewWsl(id) => home.add_wsl(id),
        Outcome::SplitTerminal(id) => home.split_after(id),
        Outcome::NewChatTab => home.new_chat_tab(tx),
        Outcome::ComposeTab => home.compose_tab(tx),
        Outcome::CloseTab | Outcome::CloseAllTabs => {
            home.close_tabs(outcome == Outcome::CloseAllTabs, tx);
        }
        Outcome::Refresh => {
            home.key(
                &KeyEvent {
                    key: Key::Command('r'),
                    mods: rune::Mods {
                        cmd: true,
                        ..Default::default()
                    },
                },
                tx,
            );
        }
    }
}

impl super::Model {
    pub(crate) fn search_chat(&self) -> Option<krad_protocol::AgentRef> {
        self.chat_key().filter(|chat| {
            self.bridge.searchable(chat)
                || (self.page == Page::Session && self.detail.saved_page().is_some())
        })
    }
}

pub(crate) fn open_palette(s: &mut State, tx: &mut Tx) {
    s.home.menu = Menu::Closed;
    s.home.search = None;
    s.home.extensions.close_popover();
    let focus = tx.focused().map(str::to_owned);
    let find_shortcut = chat_shortcut(s, tx);
    s.palette.open(tx);
    if let Some(chat) = s.home.search_chat() {
        let live = s.home.bridge.searchable(&chat);
        s.palette.track_chat(chat, live, false);
        s.palette.add_control(
            "Find in chat",
            "Search message history",
            if !find_shortcut {
                ""
            } else if tx.key_platform() == rune::KeyPlatform::Mac {
                "⌘F"
            } else {
                "Ctrl+F"
            },
            Outcome::FindInChat,
        );
    }
    s.home
        .text_controls(&mut s.palette, focus.as_deref(), tx.key_platform());
    s.home
        .palette_controls(&mut s.palette, tx.key_platform(), focus.as_deref());
    s.home.extension_controls(&mut s.palette);
}

fn chat_shortcut(s: &State, tx: &Tx) -> bool {
    tx.focused() == Some(crate::features::chat::DRAFT)
        || (s.home.page == Page::Session && s.home.search_target(tx.focused()).is_none())
}

fn find_chat(s: &mut State, tx: &mut Tx) {
    if let Some(chat) = s.home.search_chat() {
        s.palette.open(tx);
        let live = s.home.bridge.searchable(&chat);
        s.palette.track_chat(chat, live, true);
    }
}

fn is_attention(event: &KeyEvent) -> bool {
    if !(event.mods.cmd && event.mods.shift) {
        return false;
    }
    match &event.key {
        Key::Command(c) => c.eq_ignore_ascii_case(&ATTENTION),
        Key::Text(t) => t.eq_ignore_ascii_case(ATTENTION.encode_utf8(&mut [0; 4])),
        _ => false,
    }
}

pub(crate) fn reserves_terminal_key(event: &KeyEvent, tx: &Tx) -> bool {
    super::shortcuts::primary(',').matches_tx(event, tx)
        || super::shortcuts::palette_toggle(event, tx)
}

pub(crate) fn key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if let Some(handled) = s.home.prompt_key(&event.key) {
        return handled;
    }
    if let Some(handled) = s.home.question_key(&event.key) {
        return handled;
    }
    if let Some(handled) = viewer::key(s, event, tx) {
        return handled;
    }

    if super::shortcuts::primary('f')
        .with(rune::ChordMod::Alt)
        .with(rune::ChordMod::Shift)
        .matches_tx(event, tx)
    {
        s.fps.toggle();
        return true;
    }
    if super::shortcuts::quick_open(event, tx) {
        if !s.palette.open {
            open_palette(s, tx);
        }
        return true;
    }
    if is_attention(event) || super::shortcuts::attention(event, tx) {
        s.palette.close();
        s.home.toggle(Menu::Attention);
        return true;
    }
    if super::shortcuts::primary(',').matches_tx(event, tx) {
        if !tx.key_repeat() {
            if s.palette.open {
                select(s, Outcome::Navigate(Page::Settings), tx);
            } else {
                s.home.open_settings(tx.focused().map(str::to_owned));
            }
        }
        return true;
    }
    if super::shortcuts::palette_toggle(event, tx) {
        if tx.key_repeat() {
            return true;
        }
        if s.palette.open {
            s.palette.cancel(tx);
        } else {
            open_palette(s, tx);
        }
        return true;
    }
    if !s.palette.open {
        if s.home.menu == Menu::Closed {
            if chat_shortcut(s, tx) && super::shortcuts::primary('f').matches_tx(event, tx) {
                find_chat(s, tx);
                if s.palette.open {
                    return true;
                }
            }
            if let Some(step) = super::navigation::shortcut(event, tx) {
                return super::navigation::go(s, step, tx);
            }
        }
        return s.home.key(event, tx) || s.home.extension_key(event, tx);
    }
    if event.key == Key::Escape {
        s.palette.cancel(tx);
        return true;
    }
    match s.palette.key(event, s.home.environment()) {
        KeyAction::Note(hit) => palette::notes::show(s, &hit, tx),
        KeyAction::Message(chat, index) => palette::chat::show(s, &chat, index, tx),
        KeyAction::Ignored => return false,
        KeyAction::Handled => {
            if matches!(event.key, Key::Down | Key::Up) {
                tx.scroll_center_unless_visible_in_instant(
                    palette::LIST,
                    format!("palette-item-{}", s.palette.selected),
                );
            }
        }
        KeyAction::Select(outcome) => select(s, outcome, tx),
    }
    true
}

pub(crate) fn poll(s: &mut State, tx: &mut Tx) -> bool {
    let changed = s.home.sync_prompt(tx);
    if changed || s.home.bridge.prompt().is_some() {
        return changed;
    }
    let changed = s.home.sync_question(tx);
    if changed || s.home.bridge.question().is_some() {
        return changed;
    }

    if s.palette.open {
        let chat = s.palette.poll_chat(&s.home, tx);
        let access = s.palette.wants_files()
            && s.home.page != Page::Editor
            && s.home.page != Page::Notes
            && s.home.environment().is_some_and(|env| !env.local)
            && s.home.poll_remote_files(tx, true);
        return chat
            | access
            | s.palette.poll_files(&s.home, tx)
            | s.palette.poll_notes(&s.home, tx);
    }
    if s.home.page != Page::NewChat {
        return false;
    }
    let animated = s.home.arcade_visible() && s.home.arcade.tick(tx);
    match s.home.start_chat.take_intent() {
        Some(Intent::Palette) => open_palette(s, tx),
        Some(Intent::Variants) => {
            s.home.variants.begin(&s.home.start_chat.draft.text);
            s.home.navigate(Page::Variants);
            tx.focus("variant-prompt", false);
        }
        Some(Intent::Kraddies) => s.home.navigate(Page::Kraddie),
        None => return animated,
    }
    true
}

pub(crate) fn view(s: &State, cx: &Cx<State>) -> El {
    let root = s.fps.overlay(super::view(s, cx), cx.window_size().0);
    let root = root
        .children(super::extensions::popover::view(&s.home, cx))
        .children(super::extensions::menu::view(&s.home, cx))
        .children(super::extensions::toasts::view(
            &s.home.extension_toasts,
            cx.window_size().0,
        ));
    if let Some(dialog) = super::sign_in::view(&s.home, cx.window_size()) {
        return root.child(dialog);
    }
    if let Some(dialog) = super::question::view(&s.home, cx.window_size()) {
        return root.child(dialog);
    }
    if let Some(viewer) = &s.home.viewer {
        return root.child(viewer::view(viewer, cx.window_size()));
    }
    if !s.palette.open {
        return root;
    }
    let (width, height) = cx.window_size();
    root.child(palette::view(
        &s.palette,
        s.home.environment(),
        width,
        height,
        Handlers {
            select,
            close: |s, tx| s.palette.cancel(tx),
            hover: |s, index, over| s.palette.set_hover(index, over),
            edit: |s| &mut s.palette.query,
            change: |s| s.palette.reset_selection(),
            key,
        },
    ))
}

#[cfg(test)]
mod tests {
    use crate::{
        runtime::profile::{Environment, Group, Profile, Session},
        shell::{Load, Menu},
        State, WINDOW,
    };
    use rune::{Env, Key, KeyEvent, Runtime};

    #[test]
    fn palette_opens_a_real_session_in_another_project() {
        let mut state = State::default();
        state.home.profile = Load::Ready(Profile {
            environments: vec![Environment {
                groups: vec![
                    Group::default(),
                    Group {
                        sessions: vec![Session {
                            title: "Target".into(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        });
        let mut rt = Runtime::new(
            state,
            crate::view,
            WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.set_key_platform(rune::KeyPlatform::Mac);
        rt.frame(0.);
        rt.update(|s, tx| {
            assert!(crate::on_key(
                s,
                &KeyEvent {
                    key: Key::Command('k'),
                    mods: rune::Mods {
                        cmd: true,
                        ..Default::default()
                    }
                },
                tx
            ));
        });
        rt.frame(0.01);
        assert!(rt.state.palette.open);
        rt.key(KeyEvent {
            key: Key::Enter,
            mods: rune::Mods::default(),
        });
        rt.frame(0.02);
        assert!(!rt.state.palette.open);
        assert_eq!(rt.state.home.group, 1);
        assert_eq!(rt.state.home.session, Some(0));
        assert!(!rt.state.preview);
    }

    #[test]
    fn large_palette_wraps_to_views_and_back_to_the_last_session() {
        let mut state = State::default();
        state.home.profile = Load::Ready(Profile {
            environments: vec![Environment {
                groups: vec![
                    Group::default(),
                    Group {
                        sessions: (0..7077)
                            .map(|i| Session {
                                title: format!("Chat {i}"),
                                ..Session::default()
                            })
                            .collect(),
                        ..Group::default()
                    },
                ],
                ..Environment::default()
            }],
            ..Profile::default()
        });
        let mut rt = Runtime::new(
            state,
            crate::view,
            WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.set_strict_keys(true);
        rt.set_system_reduced_motion(true);
        rt.update(super::open_palette);
        rt.frame(0.);
        rt.frame(0.02);
        assert!(rt.find("palette-item-0").is_some());
        assert!(rt.find("palette-item-4000").is_none());
        assert!(rt.find("palette-item-7076").is_none());
        let press = |rt: &mut Runtime<State>, key| {
            rt.key(KeyEvent {
                key,
                mods: rune::Mods::default(),
            });
            rt.frame(0.02);
            rt.frame(0.02);
        };
        press(&mut rt, Key::Up);
        let last = rt.state.palette.selected;
        assert!(last > 7076);
        assert!(rt.find(&format!("palette-item-{last}")).is_some());
        assert!(rt.find("palette-item-0").is_none());
        for _ in 7076..last {
            press(&mut rt, Key::Up);
        }
        assert!(rt.find("palette-item-7076").is_some());
        press(&mut rt, Key::Enter);
        assert_eq!(rt.state.home.group, 1);
        assert_eq!(rt.state.home.selected(), Some(7076));
    }

    fn attention_shortcut(key: Key) -> KeyEvent {
        KeyEvent {
            key,
            mods: rune::Mods {
                cmd: true,
                shift: true,
                ..Default::default()
            },
        }
    }

    #[test]
    fn shift_command_a_toggles_attention_and_closes_the_palette() {
        for key in [Key::Command('a'), Key::Command('A'), Key::Text("A".into())] {
            let mut rt = Runtime::new(
                State::default(),
                crate::view,
                WINDOW,
                Env {
                    system_dark: true,
                    scale: 1.,
                },
            );
            rt.set_strict_keys(true);
            rt.frame(0.);
            rt.update(|s, tx| {
                let focus = tx.focused().map(str::to_owned);
                s.palette.open(tx);
                s.home
                    .text_controls(&mut s.palette, focus.as_deref(), tx.key_platform());
                assert!(crate::on_key(s, &attention_shortcut(key.clone()), tx));
            });
            assert!(!rt.state.palette.open);
            assert!(rt.state.home.menu == Menu::Attention);
            rt.update(|s, tx| {
                assert!(crate::on_key(s, &attention_shortcut(key.clone()), tx));
            });
            assert!(rt.state.home.menu == Menu::Closed);
        }
    }

    #[test]
    fn command_a_without_shift_is_not_attention() {
        let mut rt = Runtime::new(
            State::default(),
            crate::view,
            WINDOW,
            Env {
                system_dark: true,
                scale: 1.,
            },
        );
        rt.frame(0.);
        rt.update(|s, tx| {
            crate::on_key(
                s,
                &KeyEvent {
                    key: Key::Command('a'),
                    mods: rune::Mods {
                        cmd: true,
                        ..Default::default()
                    },
                },
                tx,
            );
        });
        assert!(rt.state.home.menu == Menu::Closed);
    }
}
