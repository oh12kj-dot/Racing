from pathlib import Path
p=Path("build/pit-team-strategy-v4-1214/crates/sim-session/src/team_pit.rs")
s=p.read_text(encoding="utf8")
i=s.index("    #[test]\n    fn public_timing_rejoin")
s=s[:i]+'''    #[test]
    fn curved_entry_observation_uses_timing_not_a_private_call() {
        let def = PitLaneDef::from_json_str(include_str!("../../../assets/tracks/aoyama_ring.pit.json")).unwrap();
        let length = 4138.0;
        let s = def.entry_start_s + 54.0;
        let center = def.road_center_t(s, length).unwrap();
        let queued = PublicTiming { s, t: center, speed: 5.0, lap_s: 95.0, on_pit_road: false };
        assert!(observed_approach_delay(&def, length, queued, center - 0.75, 12.0) > 1.0);
        assert_eq!(observed_approach_delay(&def, length, queued, center - 0.75, 40.0), 0.0);
        let mainline = PublicTiming { t: 0.0, ..queued };
        assert_eq!(observed_approach_delay(&def, length, mainline, 0.0, 12.0), 0.0);
        let fast = PublicTiming { speed: 43.0, ..queued };
        assert_eq!(observed_approach_delay(&def, length, fast, center - 0.75, 12.0), 0.0);
    }

'''+s[i:]
p.write_text(s,encoding="utf8")
