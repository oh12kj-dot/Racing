# 2019 DB11 AMR: driver instrument enclosure and dial

Scope: driver instrument assembly of the LHD 2019 DB11 AMR. No steering
rim, palm contact, centre waterfall, cockpit camera or MC20 changes.
The procedural baseline draws one generic rounded screen and a flat
row of RPM marks. The stock cabin inspection does not show a separate
recess, optical ring or shaped outer driver hood.

## Same physical car, independent views

- [Photo 23, almost square directly into the cluster](https://www.astonmartinofgreenwich.com/imagetag/6141/23/l/Used-2019-Aston-Martin-DB11-AMR.jpg),
  1320x880. Main dark span about x53..1257 at the seat-side widest plane.
  Machined central surround approximately x392..912, giving
  520/1204=.432 of the total (uncertainty roughly 0.01). Active pale
  ring about x453..845, y313..704. Its apparent width to the bright
  machining itself (about 497px, not the entire wider surround) is
  approximately .79; circular rather than stretched horizontally.
- [Photo 22, seated/steering witness](https://www.astonmartinofgreenwich.com/imagetag/6141/22/l/Used-2019-Aston-Martin-DB11-AMR.jpg):
  broad hood between the upper wheel and side vents, around x370..982
  near its daylight boundary. The ring, hub and wheel partially overlap
  in this view; no near/far absolute depths can be recovered from pixels.
- [Photo 19, passenger-side oblique witness](https://www.astonmartinofgreenwich.com/imagetag/6141/19/l/Used-2019-Aston-Martin-DB11-AMR.jpg):
  unlit circular bezel remains clearly proud of the two dark LCD
  wings. The leather cap laps around the driver register into the
  horizontal dash; it does not float far forward separately like a tablet.

Direct frontal measurements are ratios, not a teardown or a declaration
of any precise OEM physical depth, housing thickness or angle. The same
photos support the *ordering* of the hood, machining and displays,
not their freely hidden mounting points.

## Implemented model (car-local cm)

One rolled driver binnacle with separate nested, opaque side panels
and an actual raised, machined central dial. The bright rim is a narrow
dimensioned mesh bevel; the darker barrel, bright machining and active
rim have different radii and depth rather than painted stripes on a
flat rectangle. The physical dial body's diameter is 12.40 cm; the
front-machined witness is Ø12.00 cm and the active rim is Ø9.80 cm.
The actual adjacent TFT span is 28.21 cm, giving 12.40/28.21=.440
by the case, versus about .432 observed. The bright face is slightly narrower.
The live ring to the outer 12.40 bezel/body is .790. CAD is unavailable
for the hidden structural height, thickness and exact sheen. The
angled surface is authored at +3.83° forward lean with a lifted cap;
the bright bezel projects about 1.6 cm proud of the TFT. The root of
the hood runs into the old dashboard; its width does not move the
existing vents, carpet, pedals or steering hardware.

Centre gear and rev position remain live from the assigned car's
existing replay data. Do not show a fixed speed/gear or invent any
additional telemetry. The existing procedural mesh update expects
fixed indices: all 7 gear strokes are always present, merely darkened
when off. Indices and 528 live vertices stay constant across 10 gear
and 19 RPM states. Static housing and TFT do not rebuild per frame.

Analytic gate bounds the steering envelope through the real 14° column
tilt and full roll range, plus unchanged glove/finger/paddle geometry.
It checks no intrusion into their forward plane regardless of vertical
or side position: 5.66 cm from rim, 2.88 cm from fingertips and 4.86 cm from
paddles. A visually posed driver must still be checked. The gate also
checks dial face draw order, case dimensions, approximate photo ratios
and windscreen fore-aft exclusion. Test:
python tools/audit_db11_amr_binnacle.py

Pending: native driver at neutral and full-steering views, passenger holdout with sun and shadows, display readability and no seam into the windshield or side vents. Not in the live app.
