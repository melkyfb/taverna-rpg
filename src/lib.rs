#[test]
fn custody() {
    assert!(can_take(true, false));
    assert!(!can_take(false, false));
    assert!(!can_take(true, true));
}

pub fn can_take(present: bool, held: bool) -> bool {
    present && !held
}
pub mod dice;
