# ROAD post-contact motion and recovery witness

This diagnostic is based on the held ROAD same-ribbon brake branch at 610fadbd.
It reproduces its seed-42 car #12 shoulder excursion. It does **not** claim that
the same exact car/contact occurs in the production acab6a9e trace. The
rejoin law and vehicle mechanics used by the witness are unchanged from that
production baseline. No gameplay settings or release files are changed here.

Run from the repository with its normal Windows Rust toolchain:

```powershell
cargo build --release -p sim-session --example road_recovery_witness
.	argeteleaseexamplesoad_recovery_witness.exe trace
.	argeteleaseexamplesoad_recovery_witness.exe isolate 2940
.	argeteleaseexamplesoad_recovery_witness.exe isolate 2940 14
.	argeteleaseexamplesoad_recovery_witness.exe isolate 3500
```

The example uses the ROAD 24-car sunny five-lap preset on Aoyama, restores no
states or controls, and enables actual venue walls. After a warm-up from the
grid, `isolate` retains the exact world, tyre/contacts state, completed sensor
history, and ego controller, and withdraws all other cars except explicitly
listed one-based IDs. It then steps native world physics for 900 ticks (15s),
without the race director. Output includes exact pose, heading, ground motion,
contact forces from other cars only, legal and painted limits, wheel support,
driver controls and delayed perception. The logged `body_out` is positive only
with the *whole* projected body outside the legal boundary. The printed
`return_probe` is illustrative, not a controller command.

## Evidence

- At tick 2785 (s896.66/t−7.79) following #14 contacts #12 (9.12g force/mass
  sample); overlap ends by 2790. No second car contact in the recovery traces.
- At 2937 (s957.46/t−11.97), the body already projects entirely outside the
  legal limit by 0.71m. Controller still commands 29% throttle; ground motion
  is 20.49m/s and the sideways-moving car's body-forward speed is −0.18m/s.
- At 2938 (s957.80/t−12.00) stock Rejoin takes ownership, ignores the high
  planar speed because settling compares delayed body-forward speed with
  15m/s, and commands 50% throttle/no brake/full lock. At 2940 ground motion
  is 20.33m/s, vs=20.25 and vt=−1.90m/s, body-forward −1.30m/s, yaw +88.3°
  while actual travel is −5.36°; all four wheels on gravel with grip 0.35.
  #14 is 3.92m behind at t−5.75 and #13 5.82m ahead at t−2.52, not sharing
  #12's then-outward gravel footprint. This justifies testing unloading drive
  and settling on the gravel independently of permission to cross back.
- The native run never opens Gate T by 3600; #12 is wall-adjacent at
  t≈−21.26m with wheel support on gravel and ≈7.5m/s remaining.
- Removing all traffic at 2940 opens Gate T by 2965 (0.42s); retaining only
  #14 opens by 3055 (1.92s). Both still reach t≈−21.26m and stop near
  s1049.6/t−21.19; neither body touches the legal envelope in the 15s.
- Removing all traffic late (3500) opens Gate T by 3525 (0.42s); #12 still
  traces the outer barrier location, driven forward at ≈7m/s to s1153.14,
  t−21.77. This measures proximity and displacement, not wall force.

Thus neither a more permissive gate nor stronger launch solves this witness.
A future candidate should arrest high-slip powered roll based on measured
ground motion while there is free gravel outside, with Gate T still the
authority to cross into the course. Success requires actual return in
unobstructed replay plus no commanded lane crossing with conflict, not just a
changed gate or fewer reported incidents. Validate normal runs and unaffected
GT3/Formula behavior before considering a combined release.
