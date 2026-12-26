# Desktop race formats: pit rule contract

The native client supplies the requested displayed distance in the existing
SimRaceSetup.total_laps with SIM_PRESET_APP. No new setup field or ABI layout
change is required. Other presets and other distances retain legacy timing.

- 5 laps: automatic pit calls disabled, including the legacy wall-clock
  fallback. Existing chassis, tyre, controls, and pace strategy stay enabled.
- 8 laps: each entrant has one compulsory service, physically entering the
  lane on its own active race lap 3, 4 or 5. The initial start-line crossing is
  not a completed racing lap; raw laps 3–5 at the call gate are active displayed
  laps 3–5. Finishing a service in the bays beyond S/F can occur after that
  crossing and is legal if entry was within the window.
- The base stop plan is split evenly across the three eligible laps, alternating
  adjacent grid slots and rotating by seed. One additional early strategic
  request per lap can respond to high observed tyre temperature or catching
  slower traffic, but not near another currently called car. A request never
  changes the pit gate, physical route, box, speed limit, or release controls.
- After an unserved attempt (after leaving the pit), or if a car crosses the
  lap-5 deadline without actual entry, the mandatory stop is not counted and
  the car becomes a pit-rule DNF. It is never moved to the pit by teleportation.
  Independently retired cars remain ordinary DNFs. Do not report successful
  compliance on the basis of a late or forced call alone.
- (Audit note 2026-12-21: this export was removed on 2026-12-13 in `2385483b`, zero callers; the PIT8 test reads the session directly. The rest of this item is the original record.) sim_race_pit_entry_laps is an additive exported query in vehicle-ID order.
  It reports the actual first entry lap, or 0 when there was no entry. The
  existing car-status stops field counts serviced stops, not lane visits.

Reproduction: cargo test --release -p sim-ffi
desktop_app_8_lap_pit_entries_use_the_native_setup -- --ignored --nocapture
(with PIT_TEST_LAPS=5 to run the no-pit format). This uses the same exported
FFI setup, venue, stepping, pit-entry and status calls as the desktop.
