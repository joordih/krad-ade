use super::*;
use krad_runtime::CloseMode;

fn opened() -> std::result::Result<Runtime<State>, Box<dyn std::error::Error>> {
    let env = workspace();
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    open(&mut rt);
    press(&mut rt, "archived-0");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    Ok(rt)
}

#[test]
fn closing_one_chat_archives_only_that_tab_and_can_be_undone() -> Result {
    let mut rt = opened()?;
    rt.update(|s, tx| {
        let tab = s
            .home
            .open_tabs()
            .into_iter()
            .find(|tab| tab.id() == Some(FIRST));
        if let Some(tab) = tab {
            s.home.open_tab_menu(tab, 20., tx);
        }
    });
    rt.frame(FRAME);
    press(&mut rt, "Archive chat");
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    let session = rt.state.home.tab_session().ok_or("lost session")?;
    assert_eq!(session.panes.len(), 1);
    assert_eq!(session.panes[0].id, TerminalId(13));
    open(&mut rt);
    rt.update(|s, _| s.home.reopen(Target::Chat(FIRST)));
    wait(&mut rt);
    assert_eq!(
        rt.state
            .home
            .tab_session()
            .ok_or("lost session")?
            .panes
            .len(),
        2
    );
    Ok(())
}

#[test]
fn live_delete_requires_confirmation_and_preserves_unrelated_archives() -> Result {
    let mut rt = opened()?;
    rt.update(|s, tx| s.home.ask_close_item(Some(FIRST), CloseMode::Delete, tx));
    rt.frame(FRAME);
    press(&mut rt, CANCEL);
    assert_eq!(
        rt.state
            .home
            .tab_session()
            .ok_or("lost session")?
            .panes
            .len(),
        2
    );
    rt.update(|s, tx| s.home.ask_close_item(Some(FIRST), CloseMode::Delete, tx));
    rt.frame(FRAME);
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    assert_eq!(
        rt.state
            .home
            .tab_session()
            .ok_or("lost session")?
            .panes
            .len(),
        1
    );
    rt.update(|s, tx| s.home.ask_close_item(None, CloseMode::Delete, tx));
    rt.frame(FRAME);
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    assert!(rt
        .state
        .home
        .group()
        .ok_or("missing group")?
        .sessions
        .is_empty());
    let archive = &rt
        .state
        .home
        .environment()
        .ok_or("missing workspace")?
        .archive;
    assert!(!archive.holds(FIRST));
    assert!(!archive.holds(TerminalId(13)));
    assert!(archive.holds(LOOSE));
    assert!(archive.holds(TerminalId(42)));
    Ok(())
}

#[test]
fn archived_session_deletion_confirms_its_linked_chats_and_preserves_other_groups() -> Result {
    let mut rt = opened()?;
    rt.update(|s, tx| s.home.ask_close_item(None, CloseMode::Archive, tx));
    rt.frame(FRAME);
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    open(&mut rt);
    press(&mut rt, "archive-delete-0");
    assert!(rt
        .state
        .home
        .archive
        .confirmation
        .as_ref()
        .is_some_and(|c| c.detail.contains("1 separately archived")));
    rt.update(|s, tx| {
        assert!(crate::on_key(
            s,
            &KeyEvent {
                key: Key::Escape,
                mods: Mods::default()
            },
            tx
        ));
    });
    rt.frame(FRAME);
    assert!(rt.find(FIND).is_some());
    press(&mut rt, "archive-delete-0");
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    let archive = &rt
        .state
        .home
        .environment()
        .ok_or("missing workspace")?
        .archive;
    assert!(!archive.holds(FIRST));
    assert!(!archive.holds(LOOSE));
    assert!(archive.holds(TerminalId(42)));
    Ok(())
}

#[test]
fn stale_archive_cannot_delete_a_replacement_with_the_same_id() -> Result {
    let env = workspace();
    let mut changed = env.clone();
    changed.archive.chats[0].chat.title = "Replacement".into();
    let mut rt = scene(env, Bridge::for_project(changed)?);
    wait(&mut rt);
    open(&mut rt);
    press(&mut rt, "archive-delete-1");
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    assert!(rt.state.home.archive.error().is_some());
    assert!(rt
        .state
        .home
        .environment()
        .ok_or("missing workspace")?
        .archive
        .holds(LOOSE));
    Ok(())
}

#[test]
fn archived_chat_deletion_leaves_the_parent_session_intact() -> Result {
    let env = workspace();
    let mut rt = scene(env.clone(), Bridge::for_project(env)?);
    wait(&mut rt);
    open(&mut rt);
    press(&mut rt, "archive-delete-1");
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    let archive = &rt
        .state
        .home
        .environment()
        .ok_or("missing workspace")?
        .archive;
    assert!(!archive.holds(LOOSE));
    assert!(archive.holds(FIRST));
    assert!(archive.holds(TerminalId(42)));
    Ok(())
}

#[test]
fn unresumable_chat_and_busy_chat_stay_open() -> Result {
    for busy in [true, false] {
        let mut env = workspace();
        env.reopen_archived_session(ArchivedSessionId(1))
            .ok_or("session")?;
        let node = env
            .nodes
            .iter_mut()
            .find(|node| node.id == FIRST)
            .ok_or("chat")?;
        if !busy {
            node.resume = None;
        }
        let mut setup = krad_runtime::RuntimeSetup::default();
        setup.environments.state.environments.push(env.clone());
        let client = krad_client::InProcess::new(krad_runtime::Runtime::start(setup)?);
        let mut rt = scene(env.clone(), Bridge::for_client(client.clone())?);
        wait(&mut rt);
        if busy {
            crate::runtime::mutations::edit(
                &client,
                &env,
                krad_domain::NodeEdit::Set {
                    terminal: FIRST,
                    field: krad_domain::NodeField::State(krad_domain::AgentState::Working),
                },
            )?;
        }
        rt.update(|s, tx| {
            s.home.open_in_group(0, 0);
            s.home.ask_close_item(None, CloseMode::Archive, tx);
        });
        rt.frame(FRAME);
        press(&mut rt, "archive-confirm");
        wait(&mut rt);
        assert!(rt.state.home.archive.error().is_some());
        assert_eq!(
            rt.state
                .home
                .tab_session()
                .ok_or("missing session")?
                .panes
                .len(),
            2
        );
    }
    Ok(())
}

#[test]
fn unsent_text_prevents_removal_from_the_session_menu() -> Result {
    let mut rt = opened()?;
    rt.update(|s, tx| {
        let key = s.home.chat_key();
        s.home.bridge.poll(&mut s.home.chat, key, true);
        s.home.chat.add_to_draft("Still editing", tx);
    });
    rt.frame(FRAME);
    press(&mut rt, "session-overflow");
    press(&mut rt, "session-menu-delete");
    press(&mut rt, "archive-confirm");
    assert!(rt.state.home.archive.error().is_some());
    assert_eq!(rt.state.home.chat.draft_text(), "Still editing");
    assert_eq!(
        rt.state
            .home
            .tab_session()
            .ok_or("lost session")?
            .panes
            .len(),
        2
    );
    Ok(())
}

fn context_menu(rt: &mut Runtime<State>) -> Result {
    let ([x, y, w, h], _) = rt
        .presented("rail-session-0-0")
        .ok_or("missing sidebar row")?;
    let (x, y) = (x + w / 2., y + h / 2.);
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(FRAME);
    assert!(rt.find("rail-session-menu").is_some());
    Ok(())
}

#[test]
fn sidebar_archive_targets_an_inactive_project_without_switching() -> Result {
    let mut rt = opened()?;
    rt.update(|s, _| s.home.select_group(1));
    rt.frame(FRAME);
    context_menu(&mut rt)?;
    press(&mut rt, "Archive session");
    assert_eq!(rt.state.home.group, 1);
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    let env = rt.state.home.environment().ok_or("missing workspace")?;
    assert!(env.groups[0].sessions.is_empty());
    assert!(env
        .archive
        .sessions
        .iter()
        .any(|session| session.name == "Parser"));
    assert_eq!(rt.state.home.group, 1);
    Ok(())
}

#[test]
fn sidebar_delete_can_be_cancelled_then_confirmed() -> Result {
    let mut rt = opened()?;
    context_menu(&mut rt)?;
    press(&mut rt, "Delete session…");
    press(&mut rt, CANCEL);
    assert!(rt.state.home.tab_session().is_some());
    context_menu(&mut rt)?;
    press(&mut rt, "Delete session…");
    press(&mut rt, "archive-confirm");
    wait(&mut rt);
    assert_eq!(rt.state.home.archive.error(), None);
    assert!(rt.state.home.tab_session().is_none());
    Ok(())
}

#[test]
fn replacing_a_sidebar_session_before_confirmation_blocks_delete() -> Result {
    let mut rt = opened()?;
    context_menu(&mut rt)?;
    press(&mut rt, "Delete session…");
    rt.update(|s, _| {
        if let Load::Ready(profile) = &mut s.home.profile {
            profile.environments[0].groups[0].sessions[0].id = None;
        }
    });
    rt.frame(FRAME);
    press(&mut rt, "archive-confirm");
    assert_eq!(rt.state.home.archive.error(), Some(CHANGED));
    assert!(!rt.state.home.archive.pending());
    Ok(())
}
