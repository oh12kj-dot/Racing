# GT3 paddle shift animation and cabin finishes

- Use the actual recorded forward-gear transition, never infer from speed or RPM.
  Downshift uses the left paddle and upshift uses the right paddle. Ignore initial
  engagement, neutral and reverse selection. The corresponding index/middle fingers
  curl around the blade while the palm, thumb and other fingers stay on the wheel.
- Pose evaluation is a bounded ten-tick search over already published 60 Hz frames.
  The smooth squeeze and release use replay time, so freeze and seek do not leave a
  stale animation. This is a visual response to the automatic shift, not a new source
  of simulation input. The sim DLL and race data are unchanged.
- Cook a single optional vertex-painted trim material with separate carbon weave,
  low-sheen cockpit polymer, cloth and metal roughness. Analytic detail is filtered
  at distance. The original cockpit material is the fallback.
- The regular I camera is unchanged. Script-only gt3shiftN is a QA close-up.
Windows Shipping: 24 trim materials and working cockpits. Verified right paddle on the actual #1 1->2 event (tick 412), and left paddle on #3 3->2 (tick 953), both reaching 12.5 degrees. Normal cockpit captures on all three bodies. At the rewound identical time (6.90 s), close-up mean RGB difference was <0.23 levels, vs >1.2 across channels on average from the rest pose. Visible carbon weave and different reflectance, retained moving pedals, brake lamps and afterfire. No playback starvation or nonfinite values in the smoke test. Existing simulator DLL, assets and PAKs byte-identical to the prior desktop build.
