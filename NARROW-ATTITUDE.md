# Requiring measured alternating wrong-direction steering
Broad source b08f5111 was not deployed; matches local t735 causal proof and
helps complete 5x1 and 8x37, but materially breaks 8x181 race progression.
This separate narrowed runtime leaves normal asphalt recovery on its old
attitude until the driver has actually observed a sustained alternating
mismatch repeating in both directions. There must be four alternating
bouts while the geometric supported-asphalt and traffic conditions still
pass, each of seven consecutive observations with substantial opposite
error signs after comparing both angles in the *same* original target
frame. One-sided correction never qualifies. Losing close/edge/support
clears evidence and use; no exemption based on time since race start,
rank, station, car or a previous race. Neither speed nor steer gain nor
the original settle/exit gate is changed.
17 rejoin tests pass, including new controlled false-positive one-sided,
reset and positive 4-bout proof. Once the shape is clearly classified it
can use existing lawful recent attitude under its original traffic and
traction contract until ordinary exit. Full native candidate walks
exact shipped 5x1, 8x37 and 8x181 conditions; no desktop edits.

The original symmetric .10rad evidence test was too strict in measured
controller units. Across the exact #2 trace, old raw angle and current
short angle both exceed .10rad oppositely for at most five ticks, so
eight-lap visible failure persists even though negative parity is good.
Count only materially wrong existing steering, defined by >0.1 normalized
actuator = >0.05236rad with the existing full-lock mapping, while keeping
current short attitude clearly nonzero (>0.10rad). Direct causal archive
shows these unequal but dimensionally motivated thresholds persist for
seven ticks per sign and recur at 737.3,738.317,739.317,740.333. Still
all four alternating bouts, no changes to actual steer or speed gain;
fresh paired holdouts test the amended detector.
