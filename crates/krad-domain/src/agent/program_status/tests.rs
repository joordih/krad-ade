use super::*;

fn report(id: &str, state: ProgramState) -> ProgramReport {
    ProgramReport {
        id: RecordId::parse(id).unwrap_or_default(),
        state: ReportedState::Is(state),
        kind: None,
        progress: None,
        app: None,
        title: None,
        message: None,
    }
}

fn clear(id: &str) -> ProgramReport {
    ProgramReport {
        state: ReportedState::Clear,
        ..report(id, ProgramState::Idle)
    }
}

fn ids(records: &ProgramRecords) -> Vec<String> {
    records
        .sorted()
        .into_iter()
        .map(|record| record.id.as_str().to_owned())
        .collect()
}

#[test]
fn record_ids_follow_the_specification() {
    assert_eq!(RecordId::parse(""), Some(RecordId::default()));
    assert!(RecordId::parse("build/test.unit+1").is_some());
    assert!(RecordId::parse("build//test").is_none());
    assert!(RecordId::parse("has space").is_none());
    assert!(RecordId::parse("a/".repeat(8).trim_end_matches('/')).is_some());
    assert!(RecordId::parse(&["a"; 9].join("/")).is_none());
    assert!(RecordId::parse(&"x".repeat(33)).is_none());
    assert!(AppId::parse("cargo").is_some());
    assert!(AppId::parse("claude/code").is_none());
    assert_eq!(Progress::try_from(100).map(Progress::percent), Ok(100));
    assert_eq!(Progress::try_from(101), Err(101));
}

#[test]
fn a_report_replaces_its_record_and_clear_removes_its_subtree() {
    let mut records = ProgramRecords::default();
    assert!(records.apply(report("", ProgramState::Working)));
    assert!(records.apply(report("build", ProgramState::Working)));
    assert!(records.apply(report("build/test", ProgramState::Blocked)));
    assert!(records.apply(report("buildx", ProgramState::Done)));
    assert!(!records.apply(report("buildx", ProgramState::Done)));
    assert_eq!(ids(&records), ["", "build", "build/test", "buildx"]);
    assert!(records.apply(clear("build")));
    assert_eq!(ids(&records), ["", "buildx"]);
    assert!(records.apply(clear("")));
    assert!(records.is_empty());
    assert!(!records.apply(clear("")));
}

#[test]
fn kind_and_progress_only_stay_with_the_states_that_carry_them() {
    let mut records = ProgramRecords::default();
    let progress = Progress::try_from(40).ok();
    records.apply(ProgramReport {
        kind: Some(BlockKind::Auth),
        progress,
        ..report("", ProgramState::Done)
    });
    let done = records.most_urgent().cloned();
    assert_eq!(done.as_ref().and_then(|record| record.kind), None);
    assert_eq!(done.and_then(|record| record.progress), None);
    records.apply(ProgramReport {
        kind: Some(BlockKind::Auth),
        progress,
        ..report("", ProgramState::Blocked)
    });
    let blocked = records.most_urgent().cloned();
    assert_eq!(
        blocked.as_ref().and_then(|record| record.kind),
        Some(BlockKind::Auth)
    );
    assert_eq!(
        blocked.as_ref().and_then(ProgramRecord::reason),
        Some(StateReason::AuthPending)
    );
    assert_eq!(blocked.and_then(|record| record.progress), progress);
}

#[test]
fn the_most_urgent_record_leads_whatever_the_root_says() {
    let mut records = ProgramRecords::default();
    records.apply(report("", ProgramState::Working));
    records.apply(report("eu-west", ProgramState::Blocked));
    records.apply(report("us-east", ProgramState::Done));
    let leading = records
        .most_urgent()
        .map(|record| record.id.as_str().to_owned());
    assert_eq!(leading.as_deref(), Some("eu-west"));
    assert!(records.drop_transient());
    assert_eq!(ids(&records), ["us-east"]);
    assert!(records.mark_seen());
    assert!(records.is_empty());
}

#[test]
fn past_the_limit_the_least_recently_updated_record_goes() {
    let mut records = ProgramRecords::default();
    for index in 0..PROGRAM_RECORDS_LIMIT {
        records.apply(report(&format!("job{index}"), ProgramState::Working));
    }
    records.apply(report("job0", ProgramState::Working));
    records.apply(report("late", ProgramState::Working));
    let kept = ids(&records);
    assert_eq!(kept.len(), PROGRAM_RECORDS_LIMIT);
    assert!(kept.contains(&"job0".to_owned()));
    assert!(!kept.contains(&"job1".to_owned()));
    assert!(kept.contains(&"late".to_owned()));
}

#[test]
fn shown_text_loses_direction_overrides_and_invisible_marks() {
    let text = StatusText::new("\u{202E}Apply\u{200B} 3 changes\u{2066}");
    assert_eq!(
        text.as_ref().map(StatusText::as_str),
        Some("Apply 3 changes")
    );
    assert_eq!(StatusText::new("\u{200B}\u{202C}"), None);
}
