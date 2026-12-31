# ZR1 / Revuelto: coupled real seating package, 2026-12-30

This is an independent bounded package negative control, not another arbitrary grip/knee search. Both fixed real-style adult models retain their exact arm/leg lengths, source visual steering/pedals, and previously measured geometry. No new molded seat, hard surface, controls, exterior or physics changed.

## Genuine reference, and limits

- [Chevrolet 2025 Corvette ZR1 manufacturer technical specification](https://news.chevrolet.com/newsroom.detail.html/Pages/news/us/en/2024/jul/0725-zr1.html): overall H1234mm / W2025mm / WB2723mm; headroom963mm, legroom1087mm, shoulder1382mm, hip1321mm. The latter are published interior measures, not H-to-pedal linear lengths. They do not specify H-point, roof cross section, or track/column travel.
- [2025 Corvette Owner Manual p75](https://contentdelivery.ext.gm.com/content/dam/cope/en_ca/public/pdf_assets/active/owners_manuals_browse/25.5_CHEV_Corvette_OM_en_US_U_19087388A_2025MAR10.pdf#page=75): electric tilt/telescope confirmed, no absolute adjustment range. [SAE C8 engineering report p29](https://tremec.com/wp-content/uploads/2023/05/Engineering.the_.C8.Corvette_SAE.Special.Report.pdf#page=29), 2020 C8 Stingray engineering with GM: fore-aft seat travel increased 25.4mm and backrest adjustment doubled to18° compared with predecessor. This describes changes, not absolute 2025 ZR1 seat endpoints or factory H-point. The 2020 C8 brochure 360mm steering diameter is a distinct model base, not independently verified 2025 ZR1 steering wheel dimension. Do not resize based on it.
- [Lamborghini manufacturer press kit hosted by Audi p4](https://www.audi.com/en/media-releases/lamborghini-revuelto-the-first-super-sports-v12-hybrid-hpev-15298/download#page=4): Revuelto body/chassis packaging increased cabin headroom 26mm and legroom 84mm vs Aventador Ultimae. [Revuelto emergency response guide p30](https://www.lamborghini.com/original/DAM/lamborghini/legal/emergency/2024/10_16_revuelto/REVUELTO%20EMERGENCY%20RESPONSE%20GUIDE_V7.pdf#page=30) describes real seat fore/aft, height and backrest adjustment and steering adjustment. No absolute H-point or range. [Official Revuelto model and manufacturer specifications](https://www.lamborghini.com/en-en/models/revuelto-models/revuelto) and [manufacturer digital brochure p32](https://www.lamborghini.com/original/DAM/lamborghini/facelift_2019/model_detail/revuelto/2024/brochure/06_24/REVUELTO_DIGITAL_BROCHURE_EN_2024.pdf#page=32) give exterior packaging. A licensed sim replica diameter is not OEM original part metrology.

## Actual source component geometry (cm)

The model's candidate H coordinates, steering assembly local span, ankle positions and actual posed visor centroid are measured in one source axle-centred frame. The visor centroid is area-weighted from material Dark_Visor (7), 100% head skin weights. It is neither actual eyeball nor OEM eye ellipse. Original source seat bounds are geometric modeled cushion extents, not measured OEM seat track endpoints.

| Item | ZR1 original → coupled seat candidate | Revuelto original → coupled seat candidate |
|---|---|---|
| source seat X min/max | −71/−15 | −36.08/−5.08 |
| H X/Y/Z | (−22,−35,42.85) → (−24.54,−35,42.85) | (−9,−37,38.35) → (−13,−37,38.35) |
| recline from vertical | 15→12° | 25→20° |
| fixed wheel centre | (16,−35,77) | (18,−37,75), previously proposed −4X/+3Z |
| exact local wheel assembly Y/Z span | 33.900/30.714 | 35.072/31.736 |
| active heel target | (43.26456,−31,32.34194), corrected visual pedal | (48.63190,−31,32.35263), original pedal |
| active hip-to-ankle span | 66.294→68.796 | 58.021→61.996 |
| active knee included angle | 100.06→105.37° | 84.25→91.57° |
| exact posed visor centroid X/Z | −46.273/104.655→−46.696/106.056 | −39.749/94.721→−40.630/97.579 |
| measured floor-to-proposed seat top stack | 6.059 | 2.912 |

Hypothesis: move H rear slightly within authored seat geometry, and reduce recline to preserve shoulder reach while lowering knees, avoiding another wheel translation or limb adjustment. ZR1 rear 2.54cm is a conservative modeled candidate comparable to the reported generation-to-generation travel increment (not a claim allowed factory track range); Revuelto rear 4cm is a modeled hypothesis within source 16cm forward displacement, not a claimed fraction of manufacturer legroom gain.

First known real-style signed −30 gas-neutral cross-check:

| Exact result | ZR1 | Revuelto |
|---|---:|---:|
| exterior/trim/glass body pairs | 59 | 140 |
| helmet sampled minimum roof clearance | −0.1925cm | −0.3718cm |
| steering/body intersections | 0 | 0 |
| left upper limb vs leg pairs | 137 | 124 |
| right upper limb vs leg / interleg | 0/0 | 0/0 |
| elbows | 144.50/139.97° | 141.94/121.30° |
| wrists | 27.12/33.93° | 33.96/42.65° |

Both fail external clearance and self collision despite more extended knees. No duplicate 12-pose suite run after decisive first counterexample. Keep previous held candidates disabled, do not move roof, arbitrarily change controls, shrink body, or inflate limits. The original outer silhouette is already near factory overall dimensions, so aggregate manufacturer dimensions do not support larger guesses. Future technically grounded step requires genuine dimensional cockpit metrology, OEM seat/column range and eye/H-point, or explicit physical operator geometry from verified real-car scans/different camera orthographic reference. The present qualitative OEM adjustability and published comparative gains alone cannot justify another broad search.

Diagnostic `tools/diagnostics/road_coupled_seating_package_screen.py` commit 95863193; exact project-local proof `target/driver-redesign-20261229/road-coupled-seating-package-screen.json`. Both static failures, zero UE builds or asset edits.