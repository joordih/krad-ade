use super::{c, caption, medium, El, KraddieWorkspace, Profile, State, FG, INSET, SELECTED, SUB};
use krad_domain::EnvironmentName;
use rune::{col, row};

#[derive(Clone, Copy)]
pub(super) enum Form {
    Create,
    Studio,
}

impl Form {
    fn choose(self, s: &mut State, value: Option<KraddieWorkspace>) {
        let model = &mut s.home.kraddies;
        let field = match self {
            Self::Create => model
                .creating_kraddie
                .as_mut()
                .map(|form| &mut form.workspace),
            Self::Studio => model
                .studio
                .as_mut()
                .map(|form| &mut form.original.workspace),
        };
        if let Some(field) = field {
            *field = value;
        }
    }

    fn option(
        self,
        key: String,
        title: String,
        value: Option<KraddieWorkspace>,
        active: bool,
    ) -> El {
        let hint = value.as_ref().map_or_else(
            || title.clone(),
            |workspace| workspace.repo.display().to_string(),
        );
        row()
            .key(key)
            .h(28.)
            .px(10.)
            .center()
            .radius(6.)
            .fill(c(if active { SELECTED } else { INSET }))
            .role("radio")
            .checked(active)
            .label(title.clone())
            .help(hint)
            .focusable(true)
            .child(caption(title, 12., if active { FG } else { SUB }))
            .on_press(move |s: &mut State| self.choose(s, value.clone()))
    }
}

pub(super) fn picker(profile: &Profile, form: Form, selected: Option<&KraddieWorkspace>) -> El {
    let mut options = row()
        .w_full()
        .gap(6.)
        .scroll_x()
        .role("radiogroup")
        .label("Project")
        .child(form.option(
            "kraddie-no-project".into(),
            "Unassigned".into(),
            None,
            selected.is_none(),
        ));
    let mut found = false;
    for (i, env) in profile
        .environments
        .iter()
        .enumerate()
        .filter(|(_, env)| env.local)
    {
        for (j, group) in env.groups.iter().enumerate() {
            if !group.root.is_absolute() || krad_domain::parse_wsl_path(&group.root).is_some() {
                continue;
            }
            let workspace = KraddieWorkspace {
                environment: EnvironmentName::new(env.id.clone()),
                repo: group.root.clone(),
            };
            let active = Some(&workspace) == selected;
            found |= active;
            options = options.child(form.option(
                format!("kraddie-project-{i}-{j}"),
                format!("{} · {}", env.name, group.name),
                Some(workspace),
                active,
            ));
        }
    }
    let mut body = col().gap(4.).child(medium("Project")).child(options);
    if let Some(saved) = selected.filter(|_| !found) {
        body = body.child(
            caption(
                format!(
                    "Saved · {} · {}",
                    saved.environment.as_str(),
                    saved.repo.display()
                ),
                12.,
                SUB,
            )
            .truncate_fade(),
        );
    }
    body
}
