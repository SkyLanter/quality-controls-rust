fn handoff(current_run: u64, observed_run: u64, running: bool, output_ok: bool, reviewed_same_artifact: bool, tests_pass: bool) -> Option<&'static str> {
    if current_run == 0 || observed_run != current_run || !running || !output_ok {
        return None;
    }
    if reviewed_same_artifact && tests_pass {
        Some("complete")
    } else {
        Some("review")
    }
}

#[test]
fn rejects_each_invalid_precondition_independently() {
    assert_eq!(handoff(5, 4, true, true, true, true), None);
    assert_eq!(handoff(0, 0, true, true, true, true), None);
    assert_eq!(handoff(5, 5, false, true, true, true), None);
    assert_eq!(handoff(5, 5, true, false, true, true), None);
}

#[test]
fn classifies_complete_and_missing_evidence_as_review() {
    assert_eq!(handoff(5, 5, true, true, true, true), Some("complete"));
    assert_eq!(handoff(5, 5, true, true, false, true), Some("review"));
    assert_eq!(handoff(5, 5, true, true, true, false), Some("review"));
    assert_eq!(handoff(5, 5, true, true, false, false), Some("review"));
}
