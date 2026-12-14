# ROAD SPORT nine-car qualification

Compared the shipped five-car DLL from `acab6a9e` to the released-optimizations candidate from
`e980aae1` (candidate DLL SHA256
`1924A2A2BB3EBE89D6D6BAD0689BD560C110D1AFE42D824F97E4897A606CC39B`).
These Windows native probes do not start UE or modify/write desktop settings.

## Run conditions and commands

Aoyama Ring with venue walls, 24 cars, dry weather preset 0, APP preset 2,
ROAD field 4, driver/geometry toggles 1, five laps, no stop strategy. The FFI
probe requests arm 0; the Rust checker requests arm All, but ROAD disables
pit calling before the arm can affect strategy. The FFI samples every six
60 Hz ticks (0.1 seconds). Its last crossing can be up to five ticks after
the all-checker tick observed by the per-tick Rust test. Replay and post-race
cooldown are not used for the chase measures.

Run from the repository root (PowerShell):

```powershell
cargo build --locked --release -p sim-ffi
$env:ROAD_SEED = '3'
cargo test --locked --release -p sim-session --lib road_desktop_two -- --ignored --nocapture
$env:ROAD_SEED = '1812594824'
cargo test --locked --release -p sim-session --lib road_desktop_two -- --ignored --nocapture
$env:PYTHONPATH = (Get-Location).Path
$old = 'C:/AI/App_Dev/Racing/dist/RaceSpectator-road-cabin-join-acab6a9e/RaceSpectator/Binaries/Win64/sim_ffi.dll'
$new = 'target/release/sim_ffi.dll'
python docs/evidence/road-nine/convoy_probe.py $old 1812594824
python docs/evidence/road-nine/convoy_probe.py $new 1812594824
python docs/evidence/road-nine/convoy_probe.py $new 42
```

The Rust checker asserts accepted classification for all 24, finite poses and
speed fields, road tyres, zero DNF and zero pit phases/stops. Its contact
metric counts sampled ticks with one or more car contacts, not separate
incidents, car severity, or impact magnitude. The binary probe rejects a DNF
at any sampled tick; all 24 cars reached the final crossing. On the matched
candidate the same two native pass events appeared in Rust and FFI.

| Run | Last accepted/observed tick | Finishers | Logged completed passes | Ticks with contact (Rust only) |
|---|---:|---:|---:|---:|
| Nine, seed 3 Rust | 39,162 | 24/24 | 3 | 546 |
| Nine, seed 1812594824 Rust | 39,020 | 24/24 | 2 | 474 |
| Five, seed 1812594824 FFI | 38,904 | 24/24 | 1 | not logged |
| Nine, seed 1812594824 FFI | 39,024 | 24/24 | 2 | not logged |
| Nine, seed 42 FFI | 39,090 | 24/24 | 2 | not logged |

Candidate peak speeds in km/h by stable family ID (Supra, Z, Mustang, M2,
718, R8, GT-R, FL5, GR86):
- Seed 3: 208.2, 204.3, 207.5, 212.8, 213.9, 213.0, 220.2, 198.5, 190.6.
- Seed 1812594824: 207.6, 205.2, 206.4, 212.4, 214.1, 215.1, 211.0, 200.0, 191.7.

GT3 and Formula candidate vs shipped baseline also yielded byte-identical
raw body poses and status after matched dry venue/setup and 600 ticks.

## Catch-up, passes, and low-speed queues

The probe records the longest consecutive period **the same four car IDs**
are all below 70 km/h and within a 60 m along-course span; it excludes the
first 10 s, and excludes checked and inactive cars. Position `s` uses metres
around the Aoyama lap. It does not join groups across start/finish.
The earlier broad cluster metric (26.6 s) allows changing membership, and
is not comparable to the same-four duration below.

| Run | Longest same-four cluster | IDs | Lap / sample start tick | Along-course span during samples |
|---|---:|---|---|---|
| Five, seed 1812594824 | 9.5 s | 2, 5, 10, 12 | 4 / 28,428 | 3,262–3,414 m |
| Nine, seed 1812594824 | 14.2 s | 11, 15, 20, 24 | 5 / 36,588 | 3,246–3,417 m |
| Nine, seed 42 | 12.3 s | 15, 17, 21, 22 | 4 / 29,166 | 3,245–3,419 m |

The longest queue is in the same S3 segment in both versions, and the nine-car
sample worsened that maximum by 4.7 s. This does not demonstrate a new slowdown
on a straight or rule out shorter events elsewhere. It is not evidence that
traffic behavior is fixed.

Exact observed AI pass-completed events, tick and one-based car ID:
- Five, seed 1812594824: 33,822 #21 over #16.
- Nine, seed 1812594824: 20,434 R8 #24 over 718 #20; 33,428 FL5 #6 over FL5 #5.
- Nine, seed 42: 19,823 M2 #17 over M2 #16; 33,904 FL5 #6 over Mustang #9.

Measured solo flying-lap mean in unobstructed running was 112.794 s R8,
113.867 s GT-R and 117.222 s 718 (fastest old model). Best candidate race
laps in the matched seed were 117.32 s R8 and 117.37 s GT-R. R8 #23/#24 were
sampled with a same-lap car 0.5–20 m ahead and within 2.5 m laterally for
501.7/585.5 s respectively, versus 306.7/239.8 s for the same grid slots
in the old field. These are matching grid positions, **not** equal cars.
The R8s finished P15/P22 and the GT-Rs P24/P18 in this example. The large
clear-air pace difference translates to catching, but there are few completed
passes and no demonstrated lead change. The test does not modify AI, power,
damage or grid rules.
