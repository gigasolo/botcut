// Shared by the native decoder and offline compositor. The outgoing still
// holds a retained frame so a dissolve never borrows time from removed speech.
pub const DISSOLVE_MS: u64 = 150;
pub fn eligible(out_ms: u64, in_ms: u64) -> bool {
    out_ms >= DISSOLVE_MS && in_ms >= DISSOLVE_MS
}
#[test]
fn short_shots_cut_cleanly() {
    assert!(!eligible(149, 500));
    assert!(!eligible(500, 149));
    assert!(eligible(150, 150));
    assert!(eligible(151, 151));
}
