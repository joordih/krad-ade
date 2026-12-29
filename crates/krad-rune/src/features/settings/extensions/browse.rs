use super::install::Busy;
use super::{action, card, divider, edit_settings, label, line_field, strip, Model, State};
use super::{plain_text, plain_title, SUB, WHITE};
use crate::ui::widgets::{BAD, MUTED};
use crate::ui::Load;
use krad_domain::{ExtensionEntry, IndexRepository};
use krad_extensions::index::{Compatibility, Freshness, IndexEntry, IndexOrigin, LoadedIndex};
use rune::{col, El, TextEdit};
use std::time::Duration;

const SHOWN: usize = 20;
const TAG_SEPARATOR: &str = " · ";
const MINUTE: Duration = Duration::from_mins(1);
const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Offer {
    Install,
    Installed,
    Update,
    Working,
    NeedsNewerApp,
}

fn offer(entry: &IndexEntry, installed: &[ExtensionEntry], busy: Option<&Busy>) -> Offer {
    if busy == Some(&Busy::Extension(entry.id.clone())) {
        return Offer::Working;
    }
    let compatible = entry.compatibility() == Compatibility::Supported;
    match installed.iter().find(|known| known.id == entry.id) {
        Some(known) => match &known.source {
            krad_domain::ExtensionSource::Pinned { commit, .. }
                if *commit != entry.commit && compatible =>
            {
                Offer::Update
            }
            _ => Offer::Installed,
        },
        None if compatible => Offer::Install,
        None => Offer::NeedsNewerApp,
    }
}

fn age_text(age: Duration) -> String {
    if age < MINUTE {
        return "just now".into();
    }
    let (count, unit) = if age < HOUR {
        (age.as_secs() / MINUTE.as_secs(), "min")
    } else if age < DAY {
        (age.as_secs() / HOUR.as_secs(), "h")
    } else {
        (age.as_secs() / DAY.as_secs(), "d")
    };
    format!("{count} {unit} ago")
}

fn origin_text(loaded: &LoadedIndex) -> String {
    let age = age_text(loaded.age);
    let origin = match loaded.origin {
        IndexOrigin::Fetched | IndexOrigin::Cached => format!("Updated {age}"),
        IndexOrigin::StaleCache => format!("Offline, showing the index from {age}"),
    };
    match loaded.index.problems.len() {
        0 => origin,
        1 => format!("{origin} · 1 entry could not be read"),
        many => format!("{origin} · {many} entries could not be read"),
    }
}

fn detail(entry: &IndexEntry) -> String {
    let mut parts = vec![entry.description.clone(), entry.tags.join(", ")];
    parts.retain(|part| !part.is_empty());
    plain_text(&parts.join(TAG_SEPARATOR))
}

impl Model {
    pub(super) fn choose_repository(&mut self) {
        let text = self.extensions.repository.text.trim().to_owned();
        if text.is_empty() || !self.editable() {
            return;
        }
        match text.parse::<IndexRepository>() {
            Ok(repository) => {
                self.extensions.repository = TextEdit::new("");
                self.extensions.repository_problem = None;
                self.mutate(|settings| settings.extension_index = repository);
                self.load_extension_index(Freshness::Refresh);
            }
            Err(error) => self.extensions.repository_problem = Some(error.to_string()),
        }
    }
}

fn listed_row(m: &Model, entry: &IndexEntry) -> El {
    let row = strip(8.).py(12.).child(
        col()
            .grow(1.)
            .min_w(0.)
            .gap(2.)
            .child(label(&plain_title(&entry.name), 14., WHITE).truncate())
            .child(label(&detail(entry), 12., SUB).wrap()),
    );
    let state = |text: &str| label(text, 13., SUB);
    match offer(entry, &m.settings.extensions, m.installer.busy()) {
        Offer::Working => row.child(state("Working…")),
        Offer::Installed => row.child(state("Installed")),
        Offer::NeedsNewerApp => row.child(state("Needs a newer Krad")),
        Offer::Install | Offer::Update if !m.can_install() => row,
        Offer::Install => {
            let wanted = entry.clone();
            row.child(
                action(format!("extension-install-{}", entry.id), "Install")
                    .on_press(move |s: &mut State| edit_settings(s, |m| m.install_listed(&wanted))),
            )
        }
        Offer::Update => {
            let id = entry.id.clone();
            row.child(
                action(format!("extension-listed-update-{id}"), "Update")
                    .on_press(move |s: &mut State| edit_settings(s, |m| m.update_extension(&id))),
            )
        }
    }
}

fn listing(m: &Model, loaded: &LoadedIndex) -> El {
    let found = loaded.index.search(&m.extensions.search.text);
    let mut list = card();
    for (row, entry) in found.iter().take(SHOWN).enumerate() {
        if row != 0 {
            list = list.child(divider());
        }
        list = list.child(listed_row(m, entry).key(format!("extension-listed-{}", entry.id)));
    }
    if found.is_empty() {
        list = list.child(label("No extension matches.", 14., SUB).py(16.));
    }
    let hidden = found.len().saturating_sub(SHOWN);
    col().gap(10.).child(list).children((hidden > 0).then(|| {
        label(
            &format!("{hidden} more. Search to narrow the list."),
            13.,
            MUTED,
        )
    }))
}

fn index_section(m: &Model) -> El {
    let index = &m.installer.index;
    let mut head = strip(8.).child(label("Browse", 15., WHITE).grow(1.));
    let state = match index {
        Load::Ready(loaded) => origin_text(loaded),
        Load::Failed(_) => String::new(),
        _ => "Loading…".into(),
    };
    head = head.child(label(&state, 13., MUTED));
    if matches!(index, Load::Ready(_) | Load::Failed(_)) {
        head = head.child(action("extension-index-refresh", "Refresh").on_press(
            |s: &mut State| {
                edit_settings(s, |m| m.load_extension_index(Freshness::Refresh));
            },
        ));
    }
    let mut page = col()
        .key("extensions-index")
        .gap(10.)
        .child(head.key("extension-index-head"));
    match index {
        Load::Ready(loaded) => {
            page = page
                .child(strip(0.).key("extension-search-row").child(line_field(
                    &m.extensions.search,
                    "extension-search",
                    "Search extensions",
                    "Search extensions",
                    |s| Some(&mut s.home.settings_mut()?.extensions.search),
                    |_| {},
                )))
                .child(listing(m, loaded).key("extension-index-list"));
        }
        Load::Failed(problem) => {
            page = page.child(
                label(problem, 13., BAD)
                    .key("extension-index-problem")
                    .wrap(),
            );
        }
        _ => {}
    }
    page
}

fn sources(m: &Model) -> El {
    let is_adding = m.installer.busy() == Some(&Busy::Address);
    let mut address = strip(8.).child(
        line_field(
            &m.extensions.address,
            "extension-address",
            "Git address",
            "https://github.com/owner/extension.git",
            |s| Some(&mut s.home.settings_mut()?.extensions.address),
            Model::add_from_address,
        )
        .key("extension-address-field"),
    );
    address = if is_adding {
        address.child(label("Cloning…", 13., SUB).key("extension-address-cloning"))
    } else {
        address.children(m.can_install().then(|| {
            action("extension-address-add", "Add")
                .on_press(|s: &mut State| edit_settings(s, Model::add_from_address))
        }))
    };
    let repository = strip(8.)
        .child(line_field(
            &m.extensions.repository,
            "extension-repository",
            "Extension index",
            &m.settings.extension_index.to_string(),
            |s| Some(&mut s.home.settings_mut()?.extensions.repository),
            Model::choose_repository,
        ))
        .child(
            action("extension-repository-use", "Use")
                .on_press(|s: &mut State| edit_settings(s, Model::choose_repository)),
        );
    col()
        .key("extensions-sources")
        .gap(10.)
        .child(label("Add from a git address", 15., WHITE))
        .child(address)
        .child(label("Extension index", 15., WHITE).mt(14.))
        .child(repository)
        .children(
            m.extensions
                .repository_problem
                .as_ref()
                .map(|problem| label(problem, 13., BAD).wrap()),
        )
}

pub(super) fn view(m: &Model) -> Vec<El> {
    if !m.live() || m.installer.dir.is_none() {
        return Vec::new();
    }
    vec![index_section(m), sources(m)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use krad_domain::ExtensionSource;
    use krad_extensions::index::ExtensionIndex;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    const OLD: &str = "1111111111111111111111111111111111111111";

    #[test]
    fn what_a_listed_extension_offers_depends_on_what_is_installed() -> TestResult {
        let index = ExtensionIndex::parse(
            r#"{"extensions":[
                {"id":"docker","name":"Docker","repository":"https://example.com/docker.git",
                 "commit":"2222222222222222222222222222222222222222","api":"1.0"},
                {"id":"later","name":"Later","repository":"https://example.com/later.git",
                 "commit":"2222222222222222222222222222222222222222","api":"99.0"}]}"#,
        )?;
        let docker = index.get("docker").ok_or("docker is listed")?;
        let later = index.get("later").ok_or("later is listed")?;
        let entry = |source| -> Result<ExtensionEntry, krad_domain::IdError> {
            Ok(ExtensionEntry {
                id: "docker".parse()?,
                source,
                enabled: true,
                trusted: None,
            })
        };
        let pinned = entry(ExtensionSource::Pinned {
            url: "https://example.com/docker.git".into(),
            commit: OLD.parse()?,
        })?;
        let cloned = entry(ExtensionSource::Git(
            "https://example.com/docker.git".into(),
        ))?;
        assert_eq!(offer(docker, &[], None), Offer::Install);
        assert_eq!(offer(later, &[], None), Offer::NeedsNewerApp);
        assert_eq!(offer(docker, &[pinned], None), Offer::Update);
        assert_eq!(offer(docker, &[cloned], None), Offer::Installed);
        let busy = Busy::Extension("docker".parse()?);
        assert_eq!(offer(docker, &[], Some(&busy)), Offer::Working);
        Ok(())
    }

    #[test]
    fn ages_read_in_their_largest_unit() {
        assert_eq!(age_text(Duration::from_secs(30)), "just now");
        assert_eq!(age_text(Duration::from_mins(5)), "5 min ago");
        assert_eq!(age_text(Duration::from_hours(3)), "3 h ago");
        assert_eq!(age_text(Duration::from_hours(49)), "2 d ago");
    }
}
