fn stall(ready:bool,blocked:bool,elapsed:u64,deadline:u64,fresh_result:bool)->bool{ready&&!blocked&&!fresh_result&&deadline>0&&elapsed>=deadline}

#[test]
fn threshold_edge() {
    assert!(stall(true, false, 10, 10, false));
    assert!(!stall(true, false, 9, 10, false));
    assert!(stall(true, false, 1, 1, false));
    assert!(!stall(true, false, 0, 1, false));
}

#[test] fn blockers_clear() { assert!(!stall(true, true, 100, 10, false)); assert!(!stall(false, false, 100, 10, false)); }

#[test]
fn result_and_disabled() {
    assert_eq!(stall(true, false, 100, 10, true), false);
    assert_eq!(stall(true, false, 100, 0, false), false);
    assert_eq!(stall(true, false, 0, 0, false), false);
}
