use super::{
    adapter::{Mirror, Target, Ticket},
    ghost_button,
    launcher::FORM,
    Model, Update,
};
use crate::{
    runtime::profile::Environment,
    ui::widgets::{hair, label, space, strip, GOLD, MUTED, SUB, WHITE},
    State,
};
use futures::FutureExt;
use krad_client::{InProcess, RuntimeClient};
use krad_domain::{EnvironmentName, GroupId, ProjectTask};
use krad_protocol::{Answer, Command, RepoAsk, RepoCommand};
use rune::{col, el, El, ScrollSpec, Tx};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(10);
const LIST: &str = "variant-checks";
const ROW: f32 = 30.;
const HEIGHT: f32 = ROW * 5.;

#[derive(Clone)]
pub(crate) struct TaskQuery {
    pub(crate) ticket: Ticket,
    environment: String,
    target: Target,
}

pub(super) struct Pending {
    ticket: Ticket,
    deadline: Instant,
    answer: krad_client::Answer<Answer>,
}

impl Pending {
    pub(super) fn new(client: &InProcess, query: TaskQuery) -> Self {
        Self {
            ticket: query.ticket,
            deadline: Instant::now() + TIMEOUT,
            answer: client.ask(Command::Repo(RepoCommand {
                environment: EnvironmentName::new(query.environment),
                ask: RepoAsk::Tasks {
                    root: query.target.root,
                },
            })),
        }
    }

    pub(super) fn poll(&mut self) -> Option<Update> {
        let result = match self.answer.as_mut().now_or_never() {
            Some(Ok(Answer::Tasks { tasks })) => Ok(tasks),
            Some(Ok(Answer::Failed { message, .. })) => Err(message),
            Some(Ok(_)) => Err("Unexpected task response".into()),
            Some(Err(error)) => Err(error.to_string()),
            None if Instant::now() >= self.deadline => Err("Task lookup timed out".into()),
            None => return None,
        };
        Some(Update::Tasks {
            ticket: self.ticket,
            result,
        })
    }
}

#[derive(Default)]
pub(super) struct Tasks {
    project: Option<TaskQuery>,
    queued: bool,
    open: bool,
    result: Option<Result<Vec<ProjectTask>, String>>,
    selected: Option<usize>,
}

impl Tasks {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn check(&mut self, mirrors: &[Mirror]) {
        if self.project.as_ref().is_some_and(|query| {
            !mirrors
                .iter()
                .any(|m| m.environment == query.environment && m.groups.contains(&query.target))
        }) {
            self.clear();
        }
    }

    pub(super) fn receive(&mut self, ticket: Ticket, result: Result<Vec<ProjectTask>, String>) {
        if self
            .project
            .as_ref()
            .is_some_and(|project| project.ticket == ticket)
            && self.result.is_none()
        {
            self.result = Some(result);
        }
    }

    pub(super) fn items(&self) -> &[ProjectTask] {
        match &self.result {
            Some(Ok(items)) => items,
            _ => &[],
        }
    }

    pub(super) fn ready(&self, env: &str, group: GroupId) -> bool {
        self.project
            .as_ref()
            .is_none_or(|query| query.environment == env && query.target.id == group && !self.open)
    }

    pub(super) fn selection(&self, env: &str, group: GroupId) -> Result<Option<ProjectTask>, ()> {
        if !self.ready(env, group) {
            return Err(());
        }
        self.selected
            .map(|index| self.items().get(index).cloned().ok_or(()))
            .transpose()
    }
}

impl Model {
    pub(crate) fn take_task_query(&mut self) -> Option<TaskQuery> {
        if std::mem::take(&mut self.tasks.queued) {
            return self.tasks.project.clone();
        }
        None
    }

    fn open_tasks(&mut self, env: &str, target: &Target) {
        if !self.can_act(env) || !self.mirror(env).is_some_and(|m| m.groups.contains(target)) {
            return;
        }
        self.group = Some(target.id);
        self.picker = None;
        self.tickets += 1;
        self.tasks = Tasks {
            project: Some(TaskQuery {
                ticket: Ticket(self.tickets),
                environment: env.to_owned(),
                target: target.clone(),
            }),
            queued: true,
            open: true,
            ..Tasks::default()
        };
    }
}

fn task_key(index: usize) -> String {
    format!("variant-check-{index}")
}

fn task_row(s: &State, index: usize) -> El {
    let tasks = &s.home.variants.tasks;
    let Some(task) = tasks.items().get(index) else {
        return el();
    };
    let title = task.to_string();
    strip(6.)
        .key(task_key(index))
        .role("button")
        .label(title.clone())
        .focusable(true)
        .h(ROW)
        .w_full()
        .px(8.)
        .radius(5.)
        .hover(hair())
        .child(
            label(&title, 13., WHITE)
                .min_w(0.)
                .shrink()
                .truncate_fade()
                .help_when_truncated(title),
        )
        .on_press(move |s: &mut State, tx: &mut Tx| {
            tx.instant();
            let tasks = &mut s.home.variants.tasks;
            tasks.selected = Some(index);
            tasks.open = false;
            tx.focus("variant-task", false);
        })
}

fn choices(tasks: &Tasks) -> El {
    match &tasks.result {
        None => label("Looking for project tasks…", 13., MUTED).h(HEIGHT),
        Some(Err(message)) => label(message, 13., GOLD).wrap_anywhere().w_full(),
        Some(Ok(items)) if items.is_empty() => label("No project tasks found", 13., MUTED),
        Some(Ok(items)) => col()
            .w_full()
            .h(HEIGHT.min(ROW * f32::from(u16::try_from(items.len()).unwrap_or(u16::MAX))))
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .key("variant-check-rows")
                    .w_full()
                    .growth(rune::GrowthSpec::default())
                    .virtual_rows_version(items.len())
                    .virtual_rows(
                        items.len(),
                        ROW,
                        |_: &State, i| task_key(i).into(),
                        task_row,
                    ),
            ),
    }
    .key(LIST)
}

pub(super) fn view(model: &Model, env: &Environment) -> El {
    let Some(target) = model.chosen_group(env).filter(|_| model.can_act(&env.id)) else {
        return el().key("variant-task-section");
    };
    let tasks = &model.tasks;
    let selected = tasks.selected.and_then(|index| tasks.items().get(index));
    let title = selected.map_or_else(|| "No test".to_owned(), ToString::to_string);
    let mut bar = strip(8.)
        .w_full()
        .child(label("After each attempt", 13., SUB))
        .child(
            label(&title, 13., WHITE)
                .min_w(0.)
                .shrink()
                .truncate_fade()
                .help_when_truncated(title),
        )
        .child(space());
    let environment = env.id.clone();
    let target = target.clone();
    if !tasks.open {
        bar = bar.child(
            ghost_button(
                if selected.is_some() {
                    "Change"
                } else {
                    "Choose task"
                },
                "variant-task",
            )
            .on_press(move |s: &mut State, tx: &mut Tx| {
                tx.instant();
                s.home.variants.open_tasks(&environment, &target);
                tx.scroll_center_unless_visible_in_instant(FORM, LIST);
            }),
        );
    }
    if tasks.open || selected.is_some() {
        bar = bar.child(ghost_button("Skip test", "variant-skip-test").on_press(
            |s: &mut State, tx: &mut Tx| {
                s.home.variants.tasks.clear();
                tx.focus("variant-task", false);
            },
        ));
    }
    let body = col()
        .w_full()
        .gap(4.)
        .key("variant-task-section")
        .child(bar);
    if tasks.open {
        body.child(choices(tasks))
    } else {
        body
    }
}
