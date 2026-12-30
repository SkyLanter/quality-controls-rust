pub fn watcher(missed_seconds: Option<u64>, threshold: u64, confirmed: bool) -> bool {
    threshold > 0
        && confirmed
        && matches!(missed_seconds, Some(age) if age >= threshold)
}

#[test]
fn boundary_alerts_at_threshold() {
    assert!(watcher(Some(5), 5, true), "age == threshold should alert");
    assert!(!watcher(Some(4), 5, true), "age == threshold-1 should not alert");
}

#[test]
fn unknown_none_does_not_alert() {
    assert!(!watcher(None, 10, true));
}

#[test]
fn unconfirmed_does_not_alert() {
    assert!(!watcher(Some(120), 60, false));
    assert!(!watcher(Some(60), 60, false));
    assert!(!watcher(Some(u64::MAX), 1, false));
    assert!(!watcher(None, 1, false));
}

#[test]
fn zero_threshold_never_alerts() {
    assert!(!watcher(Some(0), 0, true));
    assert!(!watcher(Some(120), 0, true));
    assert!(!watcher(None, 0, true));
    assert!(!watcher(Some(120), 0, false));
    assert!(!watcher(Some(u64::MAX), 0, true));
}
