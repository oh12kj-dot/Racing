use super::*;

sim_snapshot::state_record!(Perception { 1 => buffer, 2 => capacity, 3 => preview_delay, 4 => stabilisation_delay, 5 => rng, 6 => sigma_t, 7 => sigma_v, 8 => noise_t, 9 => noise_v, 10 => latest, 11 => traffic_noise });

sim_snapshot::state_record!(PerceivedSelf { 1 => s, 2 => t, 3 => speed, 4 => heading_error, 5 => sideslip, 6 => yaw_rate, 7 => grip_usage_max, 8 => within_limits });

sim_snapshot::state_record!(PerceivedGap { 1 => gap_s, 2 => relative_speed });

sim_snapshot::state_record!(NeighbourTruth { 1 => withdrawn, 2 => s, 3 => t, 4 => speed, 5 => id, 6 => s_dot, 7 => t_dot, 8 => yaw_rel, 9 => half_length, 10 => half_width });

#[cfg(test)]
mod tests {
    use super::*;
    use sim_snapshot::{Decoder, Encoder, State};

    #[test]
    fn checkpoint_sensitivity_perception_rng_and_delayed_frame() {
        fn bytes(perception: &Perception) -> Vec<u8> {
            let mut bytes = Vec::new();
            perception.write(&mut Encoder::new(&mut bytes)).unwrap();
            bytes
        }

        let seed = 0x6c0a_0051;
        let initial = Perception::new(&crate::DriverModel::balanced(), Rng::from_seed(seed));
        let mut live = initial.clone();
        for i in 0..12 {
            let truth = PerceivedSelf {
                s: f64::from(i),
                speed: 15.0,
                ..PerceivedSelf::zeroed()
            };
            let _ = live.update(&truth);
        }
        let checkpoint = bytes(&live);
        let mut input = Decoder::new(&checkpoint);
        let restored = Perception::read(&mut input).unwrap();
        input.finish().unwrap();
        assert_eq!(checkpoint, bytes(&restored));
        assert_eq!(restored.buffer, live.buffer);
        assert_eq!(restored.rng.snapshot_words(), live.rng.snapshot_words());

        let mut no_rng = restored.clone();
        assert_ne!(no_rng.rng.snapshot_words(), initial.rng.snapshot_words());
        no_rng.rng = initial.rng;
        assert_ne!(
            bytes(&no_rng),
            checkpoint,
            "RNG reset escaped the fingerprint"
        );

        let mut no_delay = restored;
        assert!(!no_delay.buffer.is_empty());
        no_delay.buffer = initial.buffer;
        assert_ne!(
            bytes(&no_delay),
            checkpoint,
            "delayed-frame reset escaped the fingerprint"
        );
    }
}
