#![cfg(feature = "snapshot-tools")]

use sim_math::Rng;

#[test]
fn restoring_a_midstream_checkpoint_continues_the_same_sequence() {
    let mut original = Rng::from_seed(0x6C0A_0051).derive("driver:07:perception");
    for _ in 0..137 {
        original.next_u64();
    }
    let words = original.snapshot_words();
    let mut restored = Rng::from_snapshot_words(words).unwrap();

    assert_eq!(restored.snapshot_words(), words);
    for _ in 0..256 {
        assert_eq!(restored.next_u64(), original.next_u64());
    }
    assert_eq!(restored.snapshot_words(), original.snapshot_words());
    assert!(Rng::from_snapshot_words([0; 4]).is_none());
}
