# Independent pit calls for the 8-lap spectator sprint

Road Sport, expanded GT3 and Formula AX-26 use one mandatory tyre stop on laps 3–5.
The service minima, allocated bays and existing release safety are unchanged by
this entry-policy change. Road Sport uses the touring-car service and fits a fresh
set of treaded road tyres in dry or wet conditions. All three classes keep their
five-lap sprint without pit stops. Other legacy/custom presets keep their policy.

At the pit call gate, each entrant independently compares stopping now with
checking the next lap. One evaluation per lap is recorded to avoid flickering
crew/radio orders. The score uses its own tyre wear, tyre temperature relative
to the compound's reference, recent/best lap difference and loss behind a
nearby visible slower car. For a merge forecast, the team extrapolates from
public traffic positions and completed lap times, estimating the time to cover
the pit entrance, limited section, tyre stop and exit. The next-lap traffic
estimate is discounted: it predicts a possible clean gap, not an opponent's
decision. Car positions on the physical pit road can count as current
occupancy. No opposing tyre state, scheduled lap, private pit call, team-wide
slot quota or future replay frame belongs to the inputs. The estimate is not the
safety decision for release.

Stopping early must earn its cost in current following loss, fresh tyres or
better estimated rejoin traffic. This does not force an equal distribution:
independent teams may simultaneously choose the same lap. An entrant that has
not stopped must still pit on lap 5; this deadline cannot be disabled by a
poor predicted gap. The pit controller independently enforces service, unsafe
release checks and deadlines using its normal state machine.

For A/B verification, `Pb2Config::team_pits = false` (see
[environment-switches.md](environment-switches.md); the library reads no
environment variable, and the ignored test below still maps RACING_TEAM_PITS=0 to it)
restores the previous staggered calls with the same driver seed. In
sim-session's ignored gt3_pit_timing_matrix test, TEAMDECISION output reports
the lap, explicit reason and approximate now/wait costs as seconds-equivalent.
Those scores are meant to rank an entrant's own alternatives, not predict exact
race finish times.
