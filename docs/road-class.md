# Dry production-car sprint

The production-car race uses 24 slots, fourteen distinct road-car profiles,
five laps, and no pit calls, stops or visits to the pit lane. Profile IDs follow
the solver-owned starting grid below. `sim_road_family_for_slot` maps a zero-based
slot to a zero-based family ID, with `UINT32_MAX` for an invalid slot. Future
roster selection should replace only that assignment and carry an explicit
family ID to the renderer; no UI selection is implied by the first release.

| Family | Reference | Wheelbase | Hubs F/R track | Tyre sizes F/R |
|---|---|---:|---:|---|
| 0 | Toyota GR Supra A90 3.0 8AT | 2.470m | 1.595/1.590m | 255/35ZR19, 275/35ZR19 |
| 1 | Nissan Z RZ34 Performance 6MT | 2.550m | 1.555/1.565m | 255/40R19, 275/35R19 |
| 2 | Ford Mustang S650 GT Fastback 6MT with available staggered performance tyres | 2.719m | 1.588/1.643m | 255/40R19, 275/40R19 |
| 3 | BMW M2 G87 RWD 6MT | 2.747m | 1.617/1.605m | 275/35ZR19, 285/30ZR20 |
| 4 | Porsche 718 Cayman GTS 4.0 6MT | 2.475m | 1.527/1.535m | 235/35ZR20, 265/35ZR20 |
| 5 | Audi R8 Coupé V10 performance quattro JDM 7DCT | 2.650m | 1.645/1.605m | 245/30ZR20, 305/30ZR20 |
| 6 | Nissan GT-R R35 MY2024 Premium edition JDM 6DCT | 2.780m | 1.590/1.600m | 255/40ZRF20, 285/35ZRF20 |
| 7 | Honda Civic Type R 6BA-FL5 JDM 6MT | 2.735m | 1.625/1.615m | 265/30ZR19 square |
| 8 | Toyota GR86 RZ ZN8 JDM 6MT | 2.575m | 1.520/1.550m | 215/40R18 square |
| 9 | Chevrolet Corvette C8 ZR1 ZTK Coupe (MY2025) | 2.723m | 1.685/1.678m | 275/30ZR20, 345/25ZR21 |
| 10 | Chevrolet Camaro ZL1 1LE Coupe 6MT (MY2024) | 2.811m | 1.625/1.618m* | 305/30ZR19, 325/30ZR19 |
| 11 | Aston Martin DB11 AMR V12 Coupe | 2.805m | 1.665/1.645m | 255/40ZR20, 295/35ZR20 |
| 12 | Maserati MC20 Coupe | 2.700m | 1.681/1.649m | 245/35ZR20, 305/30ZR20 |
| 13 | Ferrari 296 GTB (MY2022-, standard, no Assetto Fiorano) | 2.600m | 1.665/1.632m | 245/35ZR20, 305/35ZR20 |
| 14 | McLaren 765LT Coupe (MY2020) | 2.670m | 1.656/1.612m | 245/35R19, 305/30R20 |
| 15 | Lamborghini Revuelto (MY2024, standard 20/21-inch wheels) | 2.779m | 1.720/1.701m | 265/35ZR20, 345/30ZR21 |
| 16 | Dodge Charger R/T 1970 (black 2001 film-car look) | 2.972m | 1.516/1.504m | 245/60R15, 295/50R15 |

*Camaro hub track is an estimate, not a measurement of ZL1 1LE offsets.

### Slowest first, ROAD SPORT only

Run `cargo run --release -p sim-session --example road_clean_pace` to measure
all seventeen cars individually, not a fictional horsepower ranking. The same
balanced driver with stochastic errors disabled, seed 3, dry Aoyama Ring with
venue walls, summer tyres starting at 32 °C and 20 kg of fuel is used for each.
Discard the opening lap, then average the following three flying laps. The
example fails if the measured order and the solver roster drift apart.

| Grid positions (one-based) | Car | Solo mean (s) |
|---|---|---:|
| 1–2 | GR86 | 121.756 |
| 3–4 | Civic Type R | 121.494 |
| 5–6 | Mustang | 119.639 |
| 7–8 | Z | 119.400 |
| 9–10 | Supra | 118.861 |
| 11–12 | M2 | 118.233 |
| 13–14 | 718 | 117.222 |
| 15 | DB11 AMR | 116.967 |
| 16 | GT-R Premium | 113.867 |
| 17 | MC20 | 113.011 |
| 18 | R8 performance quattro | 112.794 |
| 19 | Charger R/T 1970 | 112.717 |
| 20 | 296 GTB | 111.956 |
| 21 | 765LT | 110.394 |
| 22 | Camaro ZL1 1LE | 109.322 |
| 23 | Revuelto | 107.039 |
| 24 | Corvette ZR1 ZTK | 104.667 |

These are simulated clear-air reference times, not real-world measurements
or prescribed race pace. The assignment is fixed before the start and does
not change power, grip, driver ability or results to enforce a finishing
order. With N families the 24-N slowest take two places and the others one.
Each road race shuffles the same seeded driver field independently
with a dedicated seat draw: the best qualifiers no longer automatically
start in the slower front cars. GT3 and AX-26 keep their qualifying order
and do not consume this map.

### Specifications

Public references: [Toyota factory brochure](https://www.toyota.com/content/dam/toyota/brochures/pdf/2025/grsupra_ebrochure.pdf#page=14),
[Nissan factory specs](https://usa.nissannews.com/en-US/releases/2025-nissan-z-specifications),
[Ford factory specs](https://www.fromtheroad.ford.com/content/dam/fordmediasite/us/en/library/2025/specs/2025_Mustang_Technical_Specs.pdf#page=2).

The 2025 M2 uses the [BMW G87 technical sheet](https://www.press.bmwgroup.com/asia/article/attachment/T0443241EN/618424)
with the manual values in parentheses: 1,705 kg DIN, 550 Nm, 353 kW, and 3.462 final drive.
The [US model-year release](https://www.press.bmwgroup.com/usa/article/attachment/T0443102EN_US/617980)
confirms the 7,200 rpm limiter. No xDrive or eight-speed values are used.
For the 718 GTS 4.0 we use the [Cayman manual technical sheet](https://newsroom.porsche.com/dam/jcr%3A5d1b4e09-a439-4c4f-880c-a0faae55c450/718%20Boxster%20GTS%204.0%20and%20718%20Cayman%20GTS%204.0%20US%20technical%20specifications_.pdf)
(3,166 lb unladen converted to 1,436 kg, 394 hp, 309 lb-ft, 3.89 final drive) and
[factory wheel sizes](https://newsroom.porsche.com/en_US/products/2020-porsche-718-gts-4-0-boxster-cayman-19748.html).
These are generation-level specifications, not a claim that every option or
market-specific 2024 weight is matched. The simulator treats the quoted mass
as its reference before adding a shared starting fuel load.

R8, GT-R, FL5 and GR86 use the [Audi Japan R8 technical brochure](https://www.audi.co.jp/dam/nemo/jp/catalogue/r8/my21/my21_r8_di_coupe_201007.pdf#page=3),
[Japan MY2024 Nissan reference](https://global.nissannews.com/ja-JP/releases/230113-01-j),
[Honda FL5 technical sheet](https://www.honda.co.jp/factbook/auto/CIVIC_TYPE_R/202209/P46.pdf), and
[Toyota GR86 technical sheet](https://toyota.jp/pages/contents/carlineup/archive/gr86/2024-07/pdf/gr86_main_s_202407_202504.pdf#page=9).
The regular GT-R Premium uses the JDM 419 kW/637 Nm mapping and conventional brakes,
not T-spec ceramic brakes, nor NISMO/LMS hardware. The [Nissan US MY2024 table](https://usa.nissannews.com/en-US/releases/2024-nissan-gt-r-press-kit)
provides the GR6 gear/final drive and tire sizes as an additional drivetrain reference.
Reference masses before the common 20 kg of modeled race fuel are 1,670 kg R8,
1,770 kg GT-R, 1,430 kg FL5, 1,270 kg GR86. The 8,700/7,100/7,000/7,500 rpm
cutpoints are model inputs (Audi, Honda and GR86 limiter behavior estimated).
The R8 uses the Japanese brochure's rear-side overall ratios including its two
gear-set finals; GT-R uses its rear 3.700 ratio. The physical model has one shaft
ratio per gear and does not reproduce separate transfer gearing.

R8 and GT-R use a rear-biased center-clutch approximation, not a fixed 50:50
AWD split. Nominal front shares of 20% and 8%, respectively, can rise to 50%
as measured rear tire surface speed exceeds the front, with tire stagger
accounted for. The rear locking differential and open front are separate.
The wheel-torque test checks front/rear routing and torque conservation after
transfer. FL5 is front wheel drive with front LSD; the GR86 is rear wheel drive
with rear LSD. Longitudinal grip planning uses the powered axle(s), while the
older RWD calculation stays bit-for-bit on its original code path.
The transfer curve, left/right locking, gearing reduction simplification,
CG placement and axle load fractions are simulation assumptions, not Nissan or
Audi software calibrations.

Mass, envelopes and peak engine outputs are road-model reference values, not a
manufacturer-certified build. Full torque curves, CG, suspension, brakes, aero
and the tyre thermal/wear coefficients are simulator estimates. The road class
has treaded performance-tire behavior and its own speed profiles; it does not
reuse GT3 slicks, race-suspension settings or BoP. The early road-only AI calibration uses a reserve on the planned tyre envelope, not on the physical tyre forces. No claim is made about OEM
telemetry, precise lap times or proprietary vehicle models.

Electronic speed limiters follow the reference cars: GR Supra, Nissan Z and
Mustang GT are limited to 155 mph (249 km/h), the M2 to the standard 250 km/h
(the 285 km/h M Driver's Package is not fitted), and the GR86 MT to 140 mph
(225 km/h). These are recorded as `engine.speed_limiter_mps` in the spec files;
the powertrain cuts drive torque at the limit and the planning envelope
`v_max` is clamped to the same value, so neither scripted nor driver inputs can
exceed it. The remaining cars have no electronic limiter and stay drag/gear
limited. On Aoyama every car's measured peak (solo and in the 24-car field)
stays below its limiter, so race behaviour there is unchanged.

Native ABI: `SIM_PRESET_APP`, `SimRaceSetup.mixed = SIM_APP_FIELD_ROAD` (4),
`total_laps = 5`, dry weather (0). Existing creators and the 32-byte setup
are unchanged. The Rust field uses its bundled nine profiles as the source of
truth. The spec string remains a readable NUL-terminated input for ABI
consistency but is not parsed for this production class.

Run `cargo test --release -p sim-session --lib road_desktop_two -- --ignored --nocapture`
for two complete fixed-seed races or set `ROAD_SEED` for a single reproduction.

### Additional ROAD production profiles

- **ZR1 ZTK, LT7 V8:** [Chevrolet MY2025 technical sheet](https://news.chevrolet.com/newsroom.detail.html/Pages/news/us/en/2024/jul/0725-zr1.html)
  establishes 1064 SAE hp at 7000 rpm (~793 kW by unit conversion; the kW column is inconsistent), 1123 Nm at 6000 rpm,
  1665 kg dry, 400/390 mm discs and the 8-speed M1K DCT. Michelin Cup 2 R and ZTK high-downforce geometry distinguish it from the base car.
  The 1735 kg pre-fuel running-mass reference, interpolated dyno shape, individual gear set and axle aero split are modeled estimates.
  The combined lift coefficient (~0.46 in downforce convention) gives roughly 5.4 kN at 215 mph, near the order of magnitude of GM's
  stated 1200 lb figure at top speed; there is no claim of matching GM's detailed aero map or test protocol.
- **Camaro ZL1 1LE, LT4 V8:** [Chevrolet MY2024 ZL1 sheet](https://media.gm.com/content/dam/Media/images/US/Vehicles/Chevrolet/Cars/Camaro_ZL1/2024/2024-Chevrolet-Camaro-ZL1-110123.pdf)
  confirms 650 SAE hp / 650 lb-ft and 1LE/manual availability. The [GM MH3 technical bulletin](https://static.nhtsa.gov/odi/tsbs/2017/MC-10126120-9999.pdf#page=4)
  supplies the 1LE-generation 2.29/1.61/1.21/1.00/0.82/0.68 manual set and 3.73 final drive, not the A10 or standard ZL1's sixth gear.
  The 1734 kg pre-fuel reference and exact 1LE aero/suspension behavior are estimates; the model is not a Collector Edition or a Garage 56 Edition.
- **DB11 AMR, AE31 V12:** [Aston Martin's AMR technical sheet](https://media.astonmartin.com/db11-amr-new-performance-flagship-of-the-db11-range/?lang=eng)
  gives 470 kW at 6500 rpm, 700 Nm from 1500 rpm, 7200 rpm maximum engine speed, 1870 kg EU kerb,
  51% front distribution, 2.703 final drive and 400/360 mm discs. Eight-speed individual ratios use a representative automatic
  gear set, not a claim of exact Aston software/ratios. The factory 0–100 km/h benchmark is 3.7 seconds.
- **MC20, Nettuno V6:** [Maserati Japan technical sheet](https://www.maserati.com/jp/ja/news/maserati-new-era-super-sports-car-mc20-launched-in-japan)
  gives 630 PS at 7500 rpm, 730 Nm at 3000–5500 rpm, Cd 0.38, standard steel 380/350 mm discs, and the actual
  8-speed DCT ratio set with 5.174 final drive. An estimated 1540 kg running reference is used before modeled race fuel;
  do not confuse it with the published sub-1500 kg vehicle reference. The factory 0–100 km/h benchmark is below 2.9 s.
- **296 GTB, F163 V6 hybrid:** Ferrari publishes 830 cv combined, 740 Nm at 6250 rpm for the V6, a 122 kW / 315 Nm electric motor,
  40.5:59.5 weight distribution, 0–100 km/h in 2.9 s and 0–200 km/h in 7.3 s. Track widths and dry weight are from a
  [Ferrari dealer page](https://www.ferrarisouthbay.com/new-vehicles/296-gtb); the gear set and 5.56 final drive are from an
  [unverified third-party table](https://www.motormatchup.com/catalog/Ferrari/296/2025/GTB). The combined torque curve
  (V6 estimate plus the motor's limit), 1530 kg pre-fuel mass, CG, brake torque, suspension, tyre grip and lift split are estimates.
  The curve keeps the electric share all race: battery depletion and recharging are not modelled.
- **765LT, M840T V8:** McLaren's release (figures as recorded in the work prompt, `docs/car-references/add4/ADD4-PROMPT-ROAD.md`; the release itself
  could not be opened again) gives 765 PS at 7500 rpm, 800 Nm at 5500 rpm, 1339 kg DIN, 390/380 mm discs, 0–100 km/h in 2.8 s, 0–200 km/h in 7.2 s.
  The seven gear ratios, final drive, torque shape, 42% front share, CG, brake torque, suspension, tyre grip and lift split are estimates.
- **Revuelto, L545 V12 hybrid:** 825 cv at 9250 rpm and 725 Nm at 6750 rpm for the V12, 1015 cv combined, 1772 kg dry, 44% front, 410/390 mm discs and
  0–100 km/h in 2.5 s are third-party figures, not checked against a Lamborghini sheet. The combined torque curve, gear ratios, CG, brakes, suspension
  and aero are estimates. The electrically driven front axle is approximated by the existing rear-biased coupled AWD (25% to 45% front);
  rear-wheel steering, torque vectoring and battery depletion are not modelled.
- **Charger R/T 1970:** the 671 kW (900 hp) output is an **estimate / film-line value**, not a factory figure: the factory 426 Hemi was rated
  425 hp SAE gross. The curve (about 1150 Nm at 4500 rpm) is shaped to reach 671 kW at 6500 rpm. 1760 kg, the 3.54 final drive and four-speed manual
  follow the factory car; no weight was added for the supercharger. Everything else is a **custom build, as in the film (user decision, 2026-12-25)**
  and an estimate: tyre widths read from a film frame (front about 23–24 cm, rear about 27–31 cm), tyre grip mu0 1.3 (the value of the Camaro
  ZL1 1LE, chosen by the user), four discs, stiffer springs, dampers and bars, a tighter differential and quicker shifts. The model has one
  grip value per car and does not derive grip from tyre width. Quarter-mile times in the film (nine seconds) are not reached.

Common ROAD summer-tyre thermal and wear curves are retained; the respective road-legal compound grip parameters,
sizes, loads and powertrains differ. Full car-specific K&C measurements, drag, downforce distribution, effective rolling
radius, driver aids and launch strategies are not independently validated. No BoP or scenario-specific horsepower multiplier.
Use `cargo run --release -p sim-session --example road_launch_pace` for a repeatable standalone scripted launch, and
`cargo test --release -p sim-session road_desktop_two_complete_races -- --ignored --nocapture` for native pack behavior.

Flat dry chassis run, common gearing policy and scripted clutch/traction control, timed without rollout
or reaction delay (seconds). These are **vehicle simulation checks**, not target or guaranteed game start times:

| Car | 0–60 mph | 0–100 km/h | 0–200 km/h |
|---|---:|---:|---:|
| Corvette ZR1 ZTK | 4.492 | 4.617 | 8.625 |
| Camaro ZL1 1LE | 4.346 | 4.475 | 11.017 |
| DB11 AMR | 5.104 | 5.254 | 12.471 |
| MC20 | 4.362 | 4.487 | 10.304 |
| 296 GTB | 4.379 | 4.508 | 9.238 |
| 765LT | 4.438 | 4.567 | 9.079 |
| Revuelto | 3.062 | 3.296 | 7.404 |
| Charger R/T 1970 | 4.971 | 5.117 | 10.892 |

The Corvette dominates flying laps and speed buildup above 100 km/h; it does not lead this generic
standing-start fixture. The [GM Corvette performance test](https://news.chevrolet.com/newsroom.detail.html/Pages/news/us/en/2024/dec/1218-zr1.html)
quotes 2.3 seconds to 60 mph with ZTK on a prepared strip. Our fixture lacks the factory launch
control and specific surface, and Aston/Maserati also lag factory 0–100 figures. Do not treat
these measurements as verified OEM launch reproduction. Do not inflate grip or power to force
a match with a different launch protocol.
