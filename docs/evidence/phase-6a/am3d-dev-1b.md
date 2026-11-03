# Phase 6A Amendment 3d: criterion 1b on the dev races (docs/phase-6-tyres-fuel.md §13d)

Code: 83b3da3 + the 1a/1b runner split (this commit). The dev races were **re-run with the same seeds** (the old logs only keep the first 40 integrity
events, too few to build episodes) with `PB2_6A_SEED`; digests reproduce those of `am3c-falsifiers.md` (R1 0x8f399d54c0ee0733, R2 0x3ce7139b50e106b6;
mixed 0x5d15c00c012765da, no beyond-limits tick as before). Full logs: `target/am3d/`.

| Race | Seed | 1a | 1b episodes (gate <= 6, each <= 60 s, none open) | Crit 2/3/4/5 |
|---|---|---|---|---|
| R1 | 0x5C00_0002 | PASS | PASS: 1 episode (car 12, tick 214367, s 2059.6, 14.6 s) | PASS |
| R2 | 0x4900_0002 | PASS | PASS: 1 episode (car 10, tick 191335, s 2066.4, 32.9 s) | PASS (1 flag) |
| mixed | 0x4900_0002 | PASS | PASS: 0 episodes | PASS |

Information: car-ticks > 1 m beyond R1 714 (worst 10.4 m), R2 1899 (worst 16.1 m), mixed 0. The R1 onset of car 19 (tick 148803) touched the limit by
0.00 m and never exceeded 1 m, so it is not an episode. Episode ends are the last tick with a wheel outside the limits (merge window 5 s).
