use super::{management::opened, *};
use crate::shell::OpenTab;

const SECOND: TerminalId = TerminalId(13);
const DRAFT: &str = "Still thinking about it";
const DEADLINE: Duration = Duration::from_secs(10);
const PAUSE: Duration = Duration::from_millis(5);

fn until(rt: &mut Runtime<State>, what: &str, is_met: impl Fn(&Model) -> bool) {
    let started = Instant::now();
    while !is_met(&rt.state.home) {
        assert!(started.elapsed() < DEADLINE, "never {what}");
        rt.update(|s, tx| {
            s.home.poll(tx);
        });
        rt.frame(FRAME);
        std::thread::sleep(PAUSE);
    }
}

fn show(rt: &mut Runtime<State>, chat: TerminalId) {
    rt.update(|s, tx| {
        let tab = s
            .home
            .open_tabs()
            .into_iter()
            .find(|t| t.id() == Some(chat));
        if let Some(tab) = tab {
            s.home.open_tab(tab, tx);
        }
    });
    rt.frame(FRAME);
}

fn close_shown(rt: &mut Runtime<State>, mods: Mods) {
    rt.update(|s, tx| {
        let event = KeyEvent {
            key: Key::Text("w".into()),
            mods,
        };
        assert!(crate::on_key(s, &event, tx));
    });
    rt.frame(FRAME);
}

fn is_archived(home: &Model, chat: TerminalId) -> bool {
    home.environment()
        .is_some_and(|env| env.archive.holds(chat))
}

fn tabs(home: &Model) -> Vec<TerminalId> {
    home.open_tabs().iter().filter_map(OpenTab::id).collect()
}

fn primary() -> Mods {
    Mods {
        cmd: true,
        ..Mods::default()
    }
}

#[test]
fn a_closed_chat_comes_back_from_the_history_with_its_draft() -> Result {
    let mut rt = opened()?;
    show(&mut rt, FIRST);
    rt.update(|s, tx| {
        s.home.poll(tx);
        s.home.chat.add_to_draft(DRAFT, tx);
    });
    close_shown(&mut rt, primary());
    until(&mut rt, "archived", |home| is_archived(home, FIRST));
    let session = rt.state.home.tab_session().ok_or("lost session")?;
    assert_eq!(session.panes.len(), 1);
    assert_eq!(tabs(&rt.state.home), [SECOND]);

    press(&mut rt, "Chat tabs");
    press(&mut rt, "closed-chat-12");
    until(&mut rt, "reopened", |home| !is_archived(home, FIRST));
    until(&mut rt, "drafted", |home| home.chat.draft_text() == DRAFT);
    assert!(tabs(&rt.state.home).contains(&FIRST));
    assert_eq!(rt.state.home.archive.error(), None);
    Ok(())
}

#[test]
fn closing_the_last_chat_keeps_its_session_in_the_history() -> Result {
    let mut rt = opened()?;
    for chat in [FIRST, SECOND] {
        show(&mut rt, chat);
        close_shown(&mut rt, primary());
        until(&mut rt, "archived", |home| is_archived(home, chat));
    }
    let home = &rt.state.home;
    assert!(home.group().ok_or("lost project")?.sessions.is_empty());
    assert_eq!(home.closings.problem(), None);
    let env = home.environment().ok_or("lost workspace")?;
    let session = env.archive.sessions.first().ok_or("not kept")?;
    let key = format!("closed-session-{}", session.id.as_u64());

    press(&mut rt, "Chat tabs");
    press(&mut rt, &key);
    until(&mut rt, "reopened", |home| !is_archived(home, SECOND));
    assert_eq!(tabs(&rt.state.home), [SECOND]);
    Ok(())
}

#[test]
fn the_middle_button_closes_the_tab_under_it_and_keeps_its_chat() -> Result {
    let mut rt = opened()?;
    show(&mut rt, SECOND);
    let tabs_shown = rt.state.home.open_tabs();
    let first = tabs_shown.iter().find(|tab| tab.id() == Some(FIRST));
    let key = first.map(OpenTab::key).ok_or("missing tab")?;
    let ([x, y, w, h], _) = rt.presented(&key).ok_or("missing tab")?;
    rt.button_down(x + w / 3., y + h / 2., rune::PointerButton::Middle);
    rt.button_up(x + w / 3., y + h / 2., rune::PointerButton::Middle);
    rt.frame(FRAME);
    until(&mut rt, "archived", |home| is_archived(home, FIRST));
    assert_eq!(tabs(&rt.state.home), [SECOND]);
    Ok(())
}
