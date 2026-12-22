use super::*;
use crate::{
    features::chat::{view_with_meta, Meta, DRAFT},
    test_support::press,
};
use rune::{Env, Runtime};

const WINDOW: (f32, f32) = (900., 700.);

fn skill(name: &str, source: SkillSource) -> Skill {
    Skill {
        name: name.into(),
        description: format!("Does {name}"),
        source,
    }
}

fn offers() -> Offers<'static> {
    Offers {
        place: Some(("local".into(), "/repo".into())),
        harness: Some(AgentPreset::ClaudeCode),
        commands: &[],
        settings: SkillSettings::default(),
    }
}

fn chat() -> Runtime<State> {
    let mut state = State::default();
    state.home.chat.suggest.known = vec![
        skill("review", SkillSource::Claude),
        skill("lint", SkillSource::Shared("/repo/lint/SKILL.md".into())),
    ];
    let mut rt = Runtime::new(
        state,
        |s, _| view_with_meta(&s.home.chat, &[], false, None, &[], &Meta::default()),
        WINDOW,
        Env {
            system_dark: true,
            scale: 1.,
        },
    );
    rt.set_system_reduced_motion(true);
    rt.frame(0.);
    press(&mut rt, DRAFT);
    rt
}

fn typed(rt: &mut Runtime<State>, text: &str, files: &[&str]) {
    rt.paste_content(rune::ClipboardContent::new(text));
    rt.frame(0.1);
    let files: Vec<IndexEntry> = files
        .iter()
        .map(|path| IndexEntry {
            path: path.into(),
            kind: EntryKind::File,
        })
        .collect();
    rt.update(|s, tx| {
        let bridge = Bridge::disconnected();
        let home = &mut s.home.chat;
        home.suggest.listed = offers().place;
        home.suggest.sync(&home.draft, &offers(), &bridge, tx);
        if !files.is_empty() {
            home.suggest.files = Load::Ready(files);
            home.suggest.rows = home.suggest.matching(&offers());
        }
    });
    rt.frame(0.2);
}

fn draft(rt: &Runtime<State>) -> &str {
    &rt.state.home.chat.draft.text
}

#[test]
fn a_trigger_is_the_word_at_the_caret() {
    let kind = |text: &str| trigger(text, text.len()).map(|open| (open.kind, open.query));
    assert_eq!(kind("/re"), Some((Kind::Command, "re".into())));
    assert_eq!(kind("see @src/ma"), Some((Kind::Mention, "src/ma".into())));
    assert_eq!(kind("open /etc"), None);
    assert_eq!(kind("mail a@b"), None);
    assert_eq!(kind("@src/main.rs "), None);
}

#[test]
fn enter_completes_the_command_instead_of_sending() {
    let mut rt = chat();
    typed(&mut rt, "/li", &[]);
    assert!(rt.find(MENU).is_some());
    crate::test_support::key(&mut rt, Key::Enter);
    assert_eq!(draft(&rt), "/lint ");
    assert!(rt.find(MENU).is_none());
    assert!(!rt.state.home.chat.sending());
}

#[test]
fn a_file_is_chosen_with_the_arrows_or_a_press_and_escape_keeps_the_text() {
    let mut rt = chat();
    typed(&mut rt, "read @ma", &["src/main.rs", "my docs/map.md"]);
    crate::test_support::key(&mut rt, Key::Down);
    crate::test_support::key(&mut rt, Key::Enter);
    assert_eq!(draft(&rt), "read @\"my docs/map.md\" ");
    typed(&mut rt, "@ma", &["src/main.rs"]);
    press(&mut rt, &row_key(0));
    assert!(draft(&rt).ends_with(" @src/main.rs "));
    typed(&mut rt, "@x", &["x.rs"]);
    crate::test_support::key(&mut rt, Key::Escape);
    assert!(rt.find(MENU).is_none());
    assert!(draft(&rt).ends_with("@x"));
}

#[test]
fn a_shared_skill_is_sent_as_an_order_and_everything_else_as_written() {
    let suggest = Suggest {
        known: vec![skill("lint", SkillSource::Shared("/repo/lint.md".into()))],
        ..Suggest::default()
    };
    let sent = |harness, text: &str| {
        suggest.message(Some(harness), &SkillSettings::default(), text.into())
    };
    assert!(sent(AgentPreset::ClaudeCode, "/lint api").contains("/repo/lint.md"));
    assert_eq!(sent(AgentPreset::ClaudeCode, "/other"), "/other");
    assert_eq!(sent(AgentPreset::Codex, "/lint api"), "/lint api");
}
