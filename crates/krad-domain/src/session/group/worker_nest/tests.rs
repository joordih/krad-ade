use super::*;
use crate::environment::seed_environment;
use crate::group::{SessionLead, SessionSpec, WorkerSpawn, WorktreeOrigin};
use crate::ids::TerminalId;
use crate::AgentPreset;
use std::path::PathBuf;

struct Bench {
    data: EnvironmentData,
    lead: SessionId,
    chats: Vec<TerminalId>,
    worktree: GroupId,
}

fn spawned_by(bench: &mut Bench, worker: TerminalId, led_by: Option<TerminalId>) {
    bench.data.open_worker_session(
        worker,
        WorkerSpawn {
            lead: Some(bench.lead),
            led_by,
            task: "Fix the retries".to_owned(),
        },
    );
}

fn bench() -> Option<Bench> {
    let mut data = seed_environment();
    let api = data.add_group(PathBuf::from("/work/api"), None);
    let origin = WorktreeOrigin {
        repo_root: PathBuf::from("/work/api"),
        branch: "fix".to_owned(),
    };
    let worktree = data.add_group(PathBuf::from("/work/api.worktrees/fix"), Some(origin));
    let mut model = data.nodes.first()?.clone();
    data.nodes.clear();
    for id in 1..=4 {
        model.id = TerminalId(id);
        model.group = Some(api);
        data.nodes.push(model.clone());
    }
    data.next_id = 5;
    data.enter_sessions();
    data.nodes[3].group = Some(worktree);
    let chats: Vec<TerminalId> = (1..=4).map(TerminalId).collect();
    let lead = data.session_of(chats[0])?;
    let session = data.sessions.iter_mut().find(|found| found.id == lead)?;
    session.lead = Some(SessionLead::spawned_by(chats[0], AgentPreset::Codex));
    Some(Bench {
        data,
        lead,
        chats,
        worktree,
    })
}

#[test]
fn a_worktree_only_subagents_use_is_not_a_project() -> Result<(), &'static str> {
    let mut bench = bench().ok_or("no bench")?;
    let worker = bench.chats[3];
    assert!(bench.data.worker_nest().groups.is_empty());
    spawned_by(&mut bench, worker, None);
    let at = bench.data.session_of(worker).ok_or("no session")?;
    let nest = bench.data.worker_nest();
    assert_eq!(nest.leads, HashMap::from([(at, bench.lead)]));
    assert_eq!(nest.groups, HashSet::from([bench.worktree]));
    bench
        .data
        .new_session(Some(bench.worktree), SessionSpec::default());
    assert!(bench.data.worker_nest().groups.is_empty());
    Ok(())
}

#[test]
fn each_chat_of_a_session_keeps_its_own_subagents() -> Result<(), &'static str> {
    let mut bench = bench().ok_or("no bench")?;
    let [first, second, mine, theirs] = bench.chats[..] else {
        return Err("no chats");
    };
    spawned_by(&mut bench, mine, None);
    spawned_by(&mut bench, theirs, Some(second));
    let data = &mut bench.data;
    assert_eq!(data.chat_leading(mine), Some(first));
    assert_eq!(data.chat_leading(theirs), Some(second));
    assert_eq!(data.workers_closing_with(first), [mine]);
    assert_eq!(data.workers_closing_with(second), [theirs]);
    assert_eq!(data.open_workers(bench.lead), [mine, theirs]);

    data.drop_terminal(mine);
    data.drop_terminal(first);
    let left = data.lead(bench.lead).ok_or("the second lost its lead")?;
    assert_eq!(left.terminal, Some(second));
    assert_eq!(left.workers.len(), 1);
    data.drop_terminal(theirs);
    data.drop_terminal(second);
    assert!(data.lead(bench.lead).is_none());
    Ok(())
}
