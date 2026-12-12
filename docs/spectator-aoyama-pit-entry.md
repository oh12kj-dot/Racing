# Aoyama pit approach

The pit lane diverges to the driver's left on the approach to the last straight.
The line marking the edge of the main road formerly continued unbroken through
the shared asphalt on that branch. The entrance now has pavement arrows, a
PIT IN stencil and a dashed edge where the two paved corridors actually meet.
The separate solid lines and physical barriers are retained. The centreline for
these cues comes from the same Aoyama pit JSON used by the sim.

To verify the actual geometry and procedure, run:

    cargo test --release -p sim-core --test phase6b_procedure desktop_pit_entry_wall_regression -- --nocapture

The fixture enables the venue wall collision data and checks a real nose-to-box
pit run followed by release and another lap. It does not change the normal race
strategy or force a pit stop in the desktop app. Use scripted viewport names
`pitentry-driver` and `pitentry-overview` with or without
`-SimAppNoPitMarkings` for a same-binary visual comparison.
