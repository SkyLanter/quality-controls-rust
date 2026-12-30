fn claim_epoch(expected: u64, current: u64, running: bool) -> Option<u64> {
    if expected == current && !running {
        current.checked_add(1)
    } else {
        None
    }
}

#[test]
fn claim_match() {
    assert_eq!(claim_epoch(7, 7, false), Some(8));
}

#[test]
fn claim_stale() {
    assert_eq!(claim_epoch(6, 7, false), None);
}

#[test]
fn claim_running() {
    assert_eq!(claim_epoch(7, 7, true), None);
}

#[test]
fn claim_overflow() {
    assert_eq!(claim_epoch(u64::MAX, u64::MAX, false), None);
}
