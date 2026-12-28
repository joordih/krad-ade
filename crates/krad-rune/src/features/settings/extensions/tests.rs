use super::*;
use crate::features::settings::adapter::Update;
use crate::features::settings::{Access, Action};
use crate::test_support::press;
use krad_domain::{AppearanceMode, ExtensionSecretKey, ExtensionSettingValue, IdError, Settings};
use krad_extensions::Trust;
use std::fs;

#[test]
fn filtering_restarts_pagination_and_keeps_the_registered_index(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut settings = Settings::default();
    let last = PAGE * 2;
    for i in 0..=last {
        settings.extensions.push(ExtensionEntry {
            id: format!("sample-{i}").parse()?,
            source: ExtensionSource::Folder("Sample".into()),
            enabled: false,
            trusted: None,
        });
    }
    let mut m = Model::from_settings(settings);
    m.access = Access::Live;
    m.extensions.page = 1;
    m.query = rune::TextEdit::new(format!(" SAMPLE-{last} "));
    m.section_changed();
    assert_eq!(m.extensions.page, 0);
    assert_eq!(m.current_section(), Some(EXTENSIONS));
    assert!(m.extension_results().map(|(i, _)| i).eq([last]));
    let original = m.settings.extensions[last].clone();
    m.change_entry(last, &original, |e| e.enabled = true);
    assert!(m.settings.extensions[last].enabled);
    assert!(m.settings.extensions[..last].iter().all(|e| !e.enabled));
    m.query = rune::TextEdit::new("Extensions");
    m.section_changed();
    assert_eq!(m.extension_results().count(), last + 1);
    Ok(())
}

#[test]
fn trust_belongs_to_the_reviewed_files_and_only_apply_submits_it(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::temp_dir().join(format!("krad-review-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let file = dir.join(krad_extensions::api::manifest::MANIFEST_FILE);
    fs::write(
        &file,
        "id = \"docker\"\nname = \"Docker\"\nversion = \"0.1.0\"\napi = \"1.0\"\n",
    )?;
    let item = inspect(&dir, krad_extensions::add_folder(&dir)?)?;
    let mut m = Model::from_settings(Settings::default());
    m.pending.clear();
    m.access = Access::Live;
    m.query = rune::TextEdit::new("Extensions");
    m.section_changed();
    assert_ne!(m.selected, EXTENSIONS);
    assert_eq!(m.current_section(), Some(EXTENSIONS));
    assert_eq!(m.sections[EXTENSIONS].name, "Extensions");
    m.extensions.review = Load::Ready(item.clone());
    m.query = rune::TextEdit::new("Appearance");
    m.section_changed();
    assert!(!m.accepts(&item));
    m.query = rune::TextEdit::new("Extensions");
    m.section_changed();
    m.approve(&item);
    assert_eq!(m.settings.extensions, []);
    m.extensions.review = Load::Ready(item.clone());
    m.approve(&item);
    assert!(!m.accepts(&item));
    assert!(m.take_action().is_none());
    assert_eq!(m.applied().extensions, []);
    let saved = m.settings.extensions[0].clone();
    assert_eq!(inspect(&dir, saved.clone())?.trust(), Trust::Trusted);
    m.discard();
    m.approve(&item);
    assert_eq!(m.settings.extensions, []);
    m.extensions.review = Load::Ready(item.clone());
    m.approve(&item);
    m.request_apply();
    assert_eq!(
        m.take_action(),
        Some(Action::Save(Box::new(m.settings.clone())))
    );
    fs::write(dir.join("changed.txt"), "changed")?;
    assert_eq!(inspect(&dir, saved.clone())?.trust(), Trust::Asked);
    m.set_read_only("locked");
    m.extensions.review = Load::Ready(item.clone());
    m.approve(&item);
    assert_eq!(m.settings.extensions, []);
    m.access = Access::Live;
    m.settings.extensions.push(saved.clone());
    m.extensions.target = Some(0);
    assert!(!m.accepts(&item));
    m.change_entry(0, &item.entry, |e| e.enabled = false);
    assert_eq!(m.settings.extensions, [saved]);
    fs::remove_dir_all(dir)?;
    Ok(())
}

const MANIFEST: &str = r#"
id = "sample"
name = "Sample"
version = "0.1.0"
api = "1.0"

[[contributes.setting]]
key = "compact"
title = "Compact"
type = "toggle"
default = false

[[contributes.setting]]
key = "minutes"
title = "Minutes"
type = "number"
default = 5
min = 1
max = 10

[[contributes.secret]]
name = "token"
title = "Token"
"#;
const SECRET_NOTE: &str = "extension-secret-state";
const ROUNDS: usize = 500;
const PAUSE: std::time::Duration = std::time::Duration::from_millis(10);

type TestResult = Result<(), Box<dyn std::error::Error>>;

struct Folder(std::path::PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) -> TestResult {
    let done = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=krad",
            "-c",
            "user.email=krad@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .status()?;
    done.success()
        .then_some(())
        .ok_or_else(|| format!("git {args:?} failed").into())
}

fn page(settings: Settings) -> rune::Runtime<State> {
    let mut model = Model::sample(settings);
    model.selected = EXTENSIONS;
    model.installer.index = Load::Failed("offline".into());
    let mut state = State::default();
    state.home.settings = Load::Ready(model);
    let mut rt = rune::Runtime::new(
        state,
        |s, _| {
            s.home
                .settings_ref()
                .map_or_else(rune::el, crate::features::settings::view)
        },
        (1200., 2400.),
        rune::Env::new(true, 1.),
    );
    rt.set_strict_keys(true);
    rt.frame(0.);
    rt
}

fn model(rt: &mut rune::Runtime<State>) -> Result<&mut Model, &'static str> {
    rt.state.home.settings_mut().ok_or("settings are open")
}

fn run_until(
    rt: &mut rune::Runtime<State>,
    dir: &Path,
    done: impl Fn(&Model) -> bool,
) -> TestResult {
    for _ in 0..ROUNDS {
        rt.update(|s, tx| {
            edit_settings(s, |m| {
                m.poll_installer(Some(dir), true, tx);
                m.poll_extensions(tx);
                while let Some(action) = m.take_action() {
                    if let Action::Save(settings) = action {
                        m.apply(Update::Saved(settings));
                    }
                }
            });
        });
        rt.frame(0.);
        if done(model(rt)?) {
            return Ok(());
        }
        std::thread::sleep(PAUSE);
    }
    let m = model(rt)?;
    Err(format!(
        "the page never settled: busy {:?}, problem {:?}, values {:?}",
        m.installer.busy(),
        m.installer.problem,
        m.installer.values.problem
    )
    .into())
}

#[test]
fn an_extension_is_cloned_configured_and_removed_with_its_data() -> TestResult {
    let base = Folder(std::env::temp_dir().join(format!("krad-page-{}", krad_domain::new_uuid())));
    let (origin, dir) = (base.0.join("origin"), base.0.join("config"));
    fs::create_dir_all(&origin)?;
    fs::create_dir_all(&dir)?;
    git(&origin, &["init", "--quiet"])?;
    fs::write(origin.join("extension.toml"), MANIFEST)?;
    git(&origin, &["add", "."])?;
    git(&origin, &["commit", "--quiet", "-m", "first"])?;

    let mut rt = page(Settings::default());
    model(&mut rt)?.settings.appearance = AppearanceMode::Dark;
    run_until(&mut rt, &dir, |m| m.installer.values.ready())?;
    model(&mut rt)?.extensions.address = TextEdit::new(origin.to_string_lossy());
    rt.frame(0.);
    press(&mut rt, "extension-address-add");
    run_until(&mut rt, &dir, |m| m.extensions.fields.is_some())?;
    let m = model(&mut rt)?;
    assert_eq!(m.applied().extensions.len(), 1);
    assert_eq!(m.applied().extensions[0].trusted, None);
    assert_ne!(m.applied().appearance, AppearanceMode::Dark);
    assert_eq!(m.settings.appearance, AppearanceMode::Dark);
    assert!(m.dirty());

    press(&mut rt, "extension-setting-compact");
    let fields = model(&mut rt)?.extensions.fields.as_mut();
    let fields = fields.ok_or("the page has fields")?;
    fields[0].edit = TextEdit::new("50");
    fields[1].edit = TextEdit::new("t-1");
    rt.frame(0.);
    press(&mut rt, "extension-field-save-0");
    press(&mut rt, "extension-field-save-1");
    let id: krad_domain::ExtensionId = "sample".parse()?;
    let key = ExtensionSecretKey::new(&id, "token");
    let secrets = model(&mut rt)?.installer.secrets.clone();
    let saved = |dir: &Path| {
        krad_store::read_extension_settings_in(dir)
            .map_or_else(|_| std::collections::BTreeMap::new(), |kept| kept.of(&id))
    };
    run_until(&mut rt, &dir, |_| {
        !saved(&dir).is_empty() && matches!(secrets.find_extension_secret(&key), Ok(Some(_)))
    })?;
    assert_eq!(
        saved(&dir).into_iter().collect::<Vec<_>>(),
        [("compact".to_owned(), ExtensionSettingValue::Toggle(true))]
    );

    run_until(&mut rt, &dir, |m| !m.installer.values.is_storing())?;
    assert!(rt.find(SECRET_NOTE).is_some());
    rt.update(|s, _| edit_settings(s, |m| m.review_entry(0)));
    run_until(&mut rt, &dir, |m| m.extensions.fields.is_some())?;
    assert!(rt.find(SECRET_NOTE).is_none());

    let clone = dir.join("extensions").join("sample");
    assert!(clone.exists());
    press(&mut rt, "extension-remove");
    assert!(clone.exists());
    press(&mut rt, "extension-remove-confirm");
    run_until(&mut rt, &dir, |_| !clone.exists() && saved(&dir).is_empty())?;
    assert!(secrets.find_extension_secret(&key)?.is_none());
    let m = model(&mut rt)?;
    assert_eq!(m.applied().extensions, []);
    assert_eq!(m.settings.appearance, AppearanceMode::Dark);
    assert!(origin.exists());
    Ok(())
}

fn sample_entry() -> Result<ExtensionEntry, IdError> {
    Ok(ExtensionEntry {
        id: "sample".parse()?,
        source: ExtensionSource::Folder("Sample".into()),
        enabled: true,
        trusted: None,
    })
}

#[test]
fn a_refused_change_stays_as_a_draft_and_is_not_taken_for_saved() -> TestResult {
    let mut m = Model::sample(Settings::default());
    let entry = sample_entry()?;
    m.commit(|settings| settings.extensions.push(entry.clone()));
    assert!(matches!(m.take_action(), Some(Action::Save(_))));
    assert!(!m.can_commit());
    m.apply(Update::Refused("stopped".into()));
    assert_eq!(m.applied().extensions, []);
    assert_eq!(m.settings.extensions, [entry]);
    assert!(m.dirty());
    m.request_apply();
    assert!(matches!(m.take_action(), Some(Action::Save(_))));
    Ok(())
}

#[test]
fn text_from_a_manifest_is_shown_on_one_bounded_line() {
    assert_eq!(plain_title(" Trust\nme\u{202e} "), "Trust me");
    assert_eq!(
        plain_title(&"a".repeat(200)).chars().count(),
        crate::ui::plain_text::TITLE_CHARS + 1
    );
}
