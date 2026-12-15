# Rejected moving-return hold probe (766c86da)

Exact desktop Aoyama AX-26 F8 seed 57631. Native prefix extracted using
drive_review with the shipped assets. No changes to the published branch.

The aborted defence/attack around the hairpin leaves #10 and #23 on old
relative-offset plans. When those plans end, the planner immediately
replaces them for centimetre/decimetre retargets. Its minimum
velocity-preview span is largely independent of a small requested change:

| Car | Completed q → next q | New starting s and length |
|---|---|---|
| #10 | 3.5795 → 3.0000 m | s3347.46, 81.44 m |
| #23 | 3.00058 → 3.17501 m | s3358.35, 75.37 m |

At s3342 the road half-width is 6.0 m and the solo reference is already
+3.759 m. A level Formula chassis half-width of 0.95 m leaves only
1.291 m extra usable offset to the white line before more margin,
compared with commanded q3.58. The later #10 repeat retargets the same
~3 m to the same solo reference at s3652 (+5.696 m on width7.5 m):
only about 0.85 m extra would keep the upright body on paint. Its raw
command +8.689 m exceeds even the paint location before adding the
body. This segment has near-zero centreline curvature. The outbound
lane is thin because the long reference-relative offset follows the
solo turn-in, not because the full road is intrinsically too narrow.

A narrowly scoped observer candidate preserved the completed held q
when a checked return had already failed for traffic and only a same-side
sub-half-width target adjustment was pending at the 54 km/h floor.
It did not change actual safety or the lateral return gate. The first
paired difference was #11 +64.90, not the two target leaders. Planned
sub-70 km/h high-profile restriction durations at the first pair were
#10 1.70 → 1.80 s and #23 1.75 → 1.60 s. Both still show a 54.0 km/h
target and an infinite ordinary forward safety bound. This prototype
must not be integrated.

Future design: check actual yawed-body clearance and achievable lateral
dynamics for the complete attack and plausible bailout route, choosing
a legal side where available. If a move must be abandoned, obtain a
fresh space-time proof for a continuous trajectory before rebasing q
in the narrower corridor. A shorter nominal transition or wider legal
kerb is not clearance. Keep path ownership, actual overlaps, braking
hazards and yellow checks intact, and verify no downstream relocation
of the convoy or increase in body excursions outside paint.