# Independent checker classification (native race result only)

Stock witness: installed steady-rejoin release SHA 101A77A1781C5BDCC9BF8A9D26604AB4FE84D42229270771F3F72C96F8544498, exact native 8x91. #5 crossed the checker fourth at t756.50, with no retirement. The vehicle became beached in cooldown; at t808.60 stock native standings rewrite the result to P24 with DNF_BEACHED. HUD's existing independent ScanFlags already latches this particular car; this bug is demonstrated in the API, not claimed reproduced on the visible result HUD.

Candidate runtime 2825e360, SHA FE7530AF10615F345A870A08C8B29966D066F686815E4BEEEB82643BE678F29D. Driver, RaceControl, track, launch, transitions, and physics untouched. Per-car checker recording:
- finite sessions only; one physical grid crossing excluded;
- leader needs full race distance and legal result, whereas other drivers take the checker at their first valid crossing after the winner (fewer laps legitimately remain fewer laps);
- physical retirement/withdrawal/pit DNF or an incomplete/out-of-window mandatory pit at the line does not become a legal finish; exact first crossing time used, with within-tick interpolation for competing same-tick crossings;
- sorted by completed result laps first, then crossing time; unresolved cars preserve prior running/retired track order;
- public run_state, raw laps, pose, and physical retirement reason remain unchanged for traffic, director, and hazards. Scoring DNF, rank, result gap and result lap time use the latched result. In particular the hazard branch continues explicitly using the original physical retirement reason.
- no FFI layout change, not a change to physics or normal overtaking. No live edits.

Build from isolated source: cargo build -p sim-ffi --release -j 2. Dedicated unit tests exercised finite distance, launch crossing, same-tick ordering, lapped rules, invalid official crossing, and true physical retirement versus score. Separate pairs through the native C ABI use the identical retained stock binaries/assets with 20 Hz output for 5x1 and 10 Hz for 8x91.
## Verified paired replay
`python verify-checker.py` (optional 5/8 filter) confirms:
- Exact 8x91: 213,528 joined rows with no physical/pedal/lap/pose-derived/physical-state difference, no complete row difference before the winner. 13 pass events, identical OBB episode output, 24 single valid stops and terminal t889.70 both. #5 is P4 at t756.5 and stays P4 at t889.70 despite the physical retirement at t808.6; stock P21 at t808.5 and P24 with score DNF from t808.6. 22 finish at full eight; #2 and #14 were legitimately flagged on seven completed racing laps (raw 8 at t778.3/t801.7). Their later raw ninth crossings are cooldown.
- Exact 5x1: 337,080 joined observations, no physical or pre-winner row difference; same winner #1 t575.25, t702.25 endpoint, 10 true earlier DNFs, 2 pass markers, and no stops. #14 is legitimately one lap down at its own flag (raw 5 at 586.0), not at full race distance as might be inferred from a later raw cooldown crossing. Official display position and last lap timing alone change after the checker.
- These are C ABI telemetry comparisons, not claims of new solver force instrumentation or visual HUD confirmation. 10 sim-session release library tests passed. Vehicle hazard and cooldown authority unchanged by inspection and tested matched physical behavior.
