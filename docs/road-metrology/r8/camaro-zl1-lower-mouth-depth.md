# Camaro ZL1 1LE: the axial width did not fix the lower grille depth

Actual same-car [2024 1LE six-speed listing](https://carsandbids.com/auctions/3RD5OjOR/2024-chevrolet-camaro-zl1-coupe). [Front three-quarter](https://media.carsandbids.com/cdn-cgi/image/width=2080,quality=70/d9b636c2ec84ddc3bc7f2eb32861b39bdd5f9683/photos/exterior/rMpOn85o-yrgIN6m/edit/JFhPE.jpg?t=177672102648) and [axial](https://media.carsandbids.com/cdn-cgi/image/width=2080,quality=70/d9b636c2ec84ddc3bc7f2eb32861b39bdd5f9683/photos/exterior/rMpOn85o-AfH1wDC/edit/a-ua-.jpg?t=177672268042).

The original front-width edit reduced a nine-row fit on the 800x533 axial image but left the visible outer mouth rail farther aft than the 1042x695 oblique showed. On 14 oblique rows, pick the paint transition between red fascia and charcoal lip on the near side only: y=427..492 every 5, x search 82..117, maximal difference in red excess R-(G+B)/2 between samples [x+1,x+4) and [x-3,x), each averaged over three image rows. The far side is hidden by the three-quarter view; no scoring its edge, the badge, shadow or the unseen grille area.

|Source version|Axial 9x2-edge RMS|Wheel-registered three-quarter near-edge 14-row RMS|
|---|---:|---:|
|Pre-shoulder image fit|12.85 px|5.11 px|
|Axial shoulder correction|4.88 px|6.31 px|
|Keep axial shoulders and form a common fore/aft return|4.29 px|2.41 px|

The correction moves a bounded strip up to 2.5 cm forward at the front face. This is a model-space adjustment selected by two-photo comparison, **not** a measured manufacturing dimension. It tapers to zero at the wheel arch, main upper grille, eye and flank. The side of the adjacent cooler that is physically the same formed separator moves at most 1.30 cm. Projected corner-opening envelope RMS in the fixed oblique camera improves from 10.00 to 9.27 px; frontal remains 15.2 px. The actual body, mouth edge, returns and braces share the press: no overlay, detached trim, flat fake cutout or ZR1 modification.

Run: `python tools/audit_camaro_zl1_mouth.py` and `python tools/audit_camaro_zl1_fascia.py`. Checks: eye/mail slot unchanged by the return; minimum sampled longitudinal derivative 0.0752, positive face area, fender edge unchanged. Camera poses were not fitted to the grille. The wheel-registered photo was an independent holdout for the *previous* axial edit only; it enters the design of this new edit and is not a new blind validation. A foreshortened side still constrains the lamp, not the unseen aperture. Native same-camera render, highlight/edge and distance/LOD checks plus a genuinely novel front-quarter photo remain required.
