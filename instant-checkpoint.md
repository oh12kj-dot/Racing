# Immediate resumption after green-flag obstruction

User feedback after the desktop 3e138c83 release: 7 seconds of
slow following is still enough to ruin a fight; resume when safe.
The 100m in the first observation was not intended as a threshold;
when genuinely blocked, an actively chosen safe flank is desired.

Keep two separate paths in qualification:
1. Already clear forward lane during a held lateral path after an abort.
   No artificial release-proof timer. Use fresh perception, the current
   own line, projected physical footprint and rear separation, body
   clearance at both boundaries, and time-aligned forward/side traffic
   under reasonable braking bounds. This does not authorize a lane
   merge. If the proposed corridor fails its proof, retain the previous
   controller. Never suppress yellow or a higher-priority owner.
2. Actually blocked ahead. Prove that an alternate lateral path is
   reachable under braking and remains usable around the lead, rather
   than merely finding open width in a static image. Treat as a distinct
   pass decision; /root/race_dynamics has the exact trace in the
   isolated low-speed green investigation.

Current desktop seed4 #20 begins substantial acceleration at t376.40;
earlier actual contact with #15 ended t373.958, but absence of contact
alone is not a clearance proof. Prototypes v1/v2 first control difference
at t375.15 and throttle >=.45 t375.20 (1.20 s earlier); first 75 km/h
t375.90 vs 380.05. #17 close following below 75 km/h: 6.9 -> 5.95 s.
V1 changes unrelated already-fast traffic too early; rejected.
V2 restricts initiation to genuinely slow cars. Seed1 and default seed
identical, but real physical contact in the full seed4 goes 47 ->49 and
seed37 impulse slightly worsens; no release. Both direct test paths leave
the original local physical contact episodes in the reproduced window
unchanged; downstream pack differences dominate aggregate.
V3 uses same per-tick immediate permission, initially while the old line
still moves, but caps the offered speed at 22 m/s until the ordinary
checked merge/release clears. Under full qualification; no release yet.
Durable source path for scratch is based on 922870b4 plus the exact clean
3e138c83 patch already applied for old packaged simulator.

V3 full suite rejected: seed4 physical 47→53 and finish 24→23.
V4 immediately raises cap according to actual bumper margin rather than
full pedal. At seed4 the accelerator still acts at t375.20; first 75 km/h
t376.30; #17 close following 6.9→6.45 s. Full seed4 contact impulse falls
225,475→223,187 N·s, but actual episode count rises 47→49, so not shipped
under the no-additional-contact bar. Seeds 1/default stay byte-identical;
seed37 same contact count but slight impulse regression. V5 (2.0 min,
1.75 gain), V6 (3.5 min, 2.0 gain), and V7 (bounded v+2.8) are running full
seed4 replay only for triage; candidates that pass must also run all other
holdouts and 8-lap pit smoke before shipping. Scripts instant-window.py,
instant-compare.py; scenario files instant-vN-4.csv and associated
force .err. Package dist/RaceSpectator-instant-20261212 is isolated V2;
it has never been pointed to by the desktop shortcut. Live remains
dist/RaceSpectator-progress-20261212. The agent's right-flank negative
found actual 3m bumper gap cannot keep >0 after a 0.43s reaction and real
tire braking if leader brakes; earlier positioning is the target, not
hacking the green safety gate.
