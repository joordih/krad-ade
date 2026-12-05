use super::*;

fn terminal(id: u64, label: &str, position: u32) -> TargetCandidate {
    TargetCandidate {
        kind: TargetKind::Terminal,
        id: TargetId::Number(id),
        label: label.to_owned(),
        environment: Some("main".to_owned()),
        position: Some(position),
    }
}

fn query(text: &str) -> TargetQuery {
    text.parse().unwrap_or(TargetQuery::Label(String::new()))
}

fn shown(resolution: &Resolution) -> Option<String> {
    match resolution {
        Resolution::Resolved { target } => Some(target.id.to_string()),
        Resolution::NotFound | Resolution::Ambiguous { .. } | Resolution::Unknown => None,
    }
}

fn tabs() -> Vec<TargetCandidate> {
    vec![
        terminal(4, "Claude Code · 4", 1),
        terminal(7, "Codex · 7", 2),
        terminal(9, "2", 3),
        terminal(12, "Docs", 4),
        terminal(15, "docs", 5),
    ]
}

#[test]
fn queries_read_as_ids_handles_positions_or_labels() {
    assert_eq!(query("12"), TargetQuery::Id(12));
    assert_eq!(
        query("wsl:Ubuntu:42"),
        TargetQuery::Handle {
            environment: "wsl:Ubuntu".to_owned(),
            terminal: 42
        }
    );
    assert!(matches!(query("@3"), TargetQuery::Position(position) if position.get() == 3));
    assert_eq!(query("@0"), TargetQuery::Label("@0".to_owned()));
    assert_eq!(query(" api "), TargetQuery::Label("api".to_owned()));
    assert_eq!("  ".parse::<TargetQuery>(), Err(EmptyTargetQuery));
}

#[test]
fn an_id_wins_then_a_label_then_a_position() {
    let tabs = tabs();
    assert_eq!(
        shown(&resolve_target(&tabs, &query("7"))),
        Some("7".to_owned())
    );
    assert_eq!(
        shown(&resolve_target(&tabs, &query("2"))),
        Some("9".to_owned())
    );
    assert_eq!(
        shown(&resolve_target(&tabs, &query("@2"))),
        Some("7".to_owned())
    );
    assert_eq!(
        shown(&resolve_target(&tabs, &query("codex · 7"))),
        Some("7".to_owned())
    );
    assert_eq!(
        shown(&resolve_target(&tabs, &query("main:12"))),
        Some("12".to_owned())
    );
    assert_eq!(
        resolve_target(&tabs, &query("other:12")),
        Resolution::NotFound
    );
    assert_eq!(
        resolve_target(&tabs, &query("Nobody")),
        Resolution::NotFound
    );
}

#[test]
fn two_matches_in_the_winning_step_are_ambiguous_with_their_candidates() {
    let Resolution::Ambiguous { candidates } = resolve_target(&tabs(), &query("docs")) else {
        unreachable!("two tabs are called docs");
    };
    let ids: Vec<String> = candidates
        .iter()
        .map(|target| target.id.to_string())
        .collect();
    assert_eq!(ids, ["12", "15"]);
}

#[test]
fn names_match_their_id_too() {
    let owl = TargetCandidate {
        kind: TargetKind::Kraddie,
        id: TargetId::Name("owl".to_owned()),
        label: "Owl the Wise".to_owned(),
        environment: None,
        position: None,
    };
    let found = resolve_target(std::slice::from_ref(&owl), &query("OWL"));
    assert_eq!(found, Resolution::Resolved { target: owl });
}

#[test]
fn completion_offers_labels_then_positions_then_ids() {
    let tabs = tabs();
    let values: Vec<String> = complete_target(&tabs, "d")
        .into_iter()
        .map(|completion| completion.value)
        .collect();
    assert_eq!(values, ["Docs", "docs"]);
    let numbers: Vec<(String, CompletionForm)> = complete_target(&tabs, "1")
        .into_iter()
        .map(|completion| (completion.value, completion.form))
        .collect();
    assert_eq!(
        numbers,
        [
            ("@1".to_owned(), CompletionForm::Position),
            ("12".to_owned(), CompletionForm::Id),
            ("15".to_owned(), CompletionForm::Id),
        ]
    );
    assert_eq!(complete_target(&tabs, "@").len(), 5);
}

#[test]
fn a_resolution_has_its_wire_shape() -> Result<(), serde_json::Error> {
    let found = Resolution::Resolved {
        target: terminal(4, "Claude Code · 4", 1),
    };
    let line = serde_json::to_string(&found)?;
    assert_eq!(
        line,
        r#"{"status":"resolved","target":{"kind":"terminal","id":4,"label":"Claude Code · 4","environment":"main","position":1}}"#
    );
    assert_eq!(
        serde_json::from_str::<Resolution>(r#"{"status":"vanished"}"#)?,
        Resolution::Unknown
    );
    Ok(())
}
