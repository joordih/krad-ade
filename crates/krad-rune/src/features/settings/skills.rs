mod view;

use super::{Model, SKILLS};
use crate::{runtime::bridge::Bridge, ui::Load, State};
use krad_domain::{
    EnvironmentName, LibraryFilter, LibrarySkill, McpProjectFile, Settings, SkillHarness, SkillKey,
    SkillKind, PROJECT_MCP_FILE,
};
use krad_protocol::{Answer, Command, RepoAsk, RepoCommand};
use rune::{TextEdit, Tx};
use std::{collections::BTreeMap, path::PathBuf};

pub(super) use view::view;

const PROJECT_FILE_LIMIT: u64 = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) environment: String,
    pub(crate) root: Option<PathBuf>,
}

impl Place {
    fn ask(&self, ask: RepoAsk) -> Command {
        Command::Repo(RepoCommand {
            environment: EnvironmentName::new(self.environment.clone()),
            ask,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plugin {
    pub(crate) name: String,
    pub(crate) keys: Vec<SkillKey>,
}

impl Plugin {
    pub(crate) fn contents(&self) -> String {
        SkillKind::ALL
            .into_iter()
            .filter_map(|kind| {
                let count = self.keys.iter().filter(|key| key.kind == kind).count();
                let name = kind.label().to_lowercase();
                match count {
                    0 => None,
                    1 => Some(format!("1 {name}")),
                    _ => Some(format!("{count} {name}s")),
                }
            })
            .collect::<Vec<_>>()
            .join(" · ")
    }

    pub(crate) fn is_enabled(&self, settings: &Settings) -> bool {
        self.keys.iter().any(|key| settings.skills.is_enabled(key))
    }
}

fn plugins(skills: &[LibrarySkill]) -> Vec<Plugin> {
    let mut found: BTreeMap<&str, Vec<SkillKey>> = BTreeMap::new();
    for skill in skills {
        for name in skill
            .places
            .iter()
            .filter_map(|place| place.plugin.as_deref())
        {
            let keys = found.entry(name).or_default();
            if !keys.contains(&skill.key) {
                keys.push(skill.key.clone());
            }
        }
    }
    found
        .into_iter()
        .map(|(name, keys)| Plugin {
            name: name.to_owned(),
            keys,
        })
        .collect()
}

#[derive(Default)]
pub(crate) struct Library {
    place: Option<Place>,
    pending: Load<Vec<LibrarySkill>>,
    project: Load<McpProjectFile>,
    revealing: Load<()>,
    skills: Vec<LibrarySkill>,
    plugins: Vec<Plugin>,
    shown: Vec<usize>,
    filter: LibraryFilter,
    query: TextEdit,
}

impl Library {
    pub(crate) fn skills(&self) -> &[LibrarySkill] {
        &self.skills
    }

    pub(crate) fn plugins(&self) -> &[Plugin] {
        &self.plugins
    }

    pub(crate) fn project_servers(&self) -> Option<&McpProjectFile> {
        match &self.project {
            Load::Ready(file) => Some(file),
            _ => None,
        }
    }

    pub(crate) fn is_loading(&self) -> bool {
        self.skills.is_empty() && matches!(self.pending, Load::Pending(_))
    }

    pub(crate) fn problem(&self) -> Option<&str> {
        match &self.pending {
            Load::Failed(problem) => Some(problem),
            _ => None,
        }
    }

    fn listed(&mut self, skills: Vec<LibrarySkill>) {
        self.plugins = plugins(&skills);
        self.skills = skills;
        self.refilter();
    }

    fn refilter(&mut self) {
        self.filter.query.clone_from(&self.query.text);
        self.shown = self
            .skills
            .iter()
            .enumerate()
            .filter(|(_, skill)| skill.matches(&self.filter))
            .map(|(index, _)| index)
            .collect();
    }

    fn request(&mut self, place: Place, bridge: &Bridge) {
        if self.place.as_ref().is_some_and(|old| *old != place) {
            self.listed(Vec::new());
        }
        self.pending = bridge.ask(
            place.ask(RepoAsk::Skills {
                root: place.root.clone(),
            }),
            |answer| match answer {
                Answer::Skills { skills } => Some(skills),
                _ => None,
            },
        );
        self.project = place.root.as_ref().map_or(Load::Idle, |root| {
            bridge.ask(
                place.ask(RepoAsk::ReadText {
                    path: root.join(PROJECT_MCP_FILE),
                    max_bytes: PROJECT_FILE_LIMIT,
                }),
                |answer| match answer {
                    Answer::Text { text, .. } => Some(text.parse().unwrap_or_default()),
                    _ => None,
                },
            )
        });
        self.place = Some(place);
    }
}

impl Model {
    pub(crate) fn library(&self) -> &Library {
        &self.library
    }

    pub(crate) fn reload_library(&mut self) {
        self.library.pending = Load::Idle;
    }

    pub(crate) fn poll_library(
        &mut self,
        place: Option<Place>,
        is_menu_open: bool,
        bridge: &Bridge,
        tx: &mut Tx,
    ) -> bool {
        let is_wanted = is_menu_open || self.current_section() == Some(SKILLS);
        let library = &mut self.library;
        let mut changed = false;
        if let Some(place) = place.filter(|_| is_wanted) {
            if matches!(library.pending, Load::Idle) || library.place.as_ref() != Some(&place) {
                library.request(place, bridge);
                changed = true;
            }
        }
        changed |= library.project.poll(tx) | library.revealing.poll(tx);
        if library.pending.poll(tx) {
            if let Load::Ready(skills) = &mut library.pending {
                let skills = std::mem::take(skills);
                library.listed(skills);
            }
            changed = true;
        }
        changed
    }

    pub(crate) fn save_now(&mut self, edit: impl FnOnce(&mut Settings)) {
        if self.can_apply_shortcut() {
            self.mutate(edit);
            self.request_apply();
        }
    }

    fn filter_kind(&mut self, kind: Option<SkillKind>) {
        self.library.filter.kind = kind;
        self.library.refilter();
    }

    fn filter_harness(&mut self, harness: Option<SkillHarness>) {
        self.library.filter.harness = harness;
        self.library.refilter();
    }

    #[cfg(any(test, debug_assertions))]
    pub(crate) fn sample_library(&mut self, skills: Vec<LibrarySkill>) {
        self.library.place = Some(Place {
            environment: "main".into(),
            root: None,
        });
        self.library.pending = Load::Ready(Vec::new());
        self.library.listed(skills);
    }
}

pub(crate) fn set_all(settings: &mut Settings, keys: &[SkillKey], enabled: bool) {
    for key in keys {
        settings.skills.set_enabled(key.clone(), enabled);
    }
}

fn reveal(s: &mut State, index: usize) {
    let Some((place, path)) = s.home.settings_ref().and_then(|model| {
        let library = &model.library;
        let file = library.skills.get(index)?.places.first()?.file.clone();
        Some((library.place.clone()?, file))
    }) else {
        return;
    };
    let revealing = s
        .home
        .bridge
        .ask(place.ask(RepoAsk::Reveal { path }), |answer| {
            matches!(answer, Answer::Done).then_some(())
        });
    super::edit_settings(s, |model| model.library.revealing = revealing);
}

#[cfg(any(test, debug_assertions))]
pub(crate) fn samples() -> Vec<LibrarySkill> {
    use krad_domain::{SkillPlace, SkillScope};
    let place = |harness, scope, plugin: Option<&str>| SkillPlace {
        harness,
        scope,
        plugin: plugin.map(str::to_owned),
        file: PathBuf::from("/skills/sample/SKILL.md"),
    };
    let skill = |kind, name: &str, description: &str, places, clash| LibrarySkill {
        key: SkillKey::new(kind, name),
        description: description.to_owned(),
        places,
        clash,
    };
    let claude = |plugin| place(SkillHarness::ClaudeCode, SkillScope::Global, plugin);
    vec![
        skill(
            SkillKind::Skill,
            "code-review",
            "Review the changes since a fixed point along two axes",
            vec![
                claude(None),
                place(SkillHarness::Codex, SkillScope::Global, None),
            ],
            true,
        ),
        skill(
            SkillKind::Skill,
            "deploy",
            "Deploy the current project to the hosting provider",
            vec![claude(Some("hosting"))],
            false,
        ),
        skill(
            SkillKind::Command,
            "status",
            "Show the state of the latest deployments",
            vec![claude(Some("hosting"))],
            false,
        ),
        skill(
            SkillKind::Agent,
            "planner",
            "Breaks a change into small ordered steps",
            vec![place(SkillHarness::Opencode, SkillScope::Project, None)],
            false,
        ),
    ]
}

#[cfg(test)]
mod tests;
