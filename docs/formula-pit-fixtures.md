# Formula pit release-light fixtures

The signal used to be a prop of an animated pit crew slot. A slot is acquired on approach and cleared after withdrawal. That made the support and its housing appear and disappear even though they are bolted to the pit apron.

Both Formula race lengths now build the same fixtures during track setup. The unlit optics, housing and support have no playback visibility updates. In the eight-lap race, only the colour follows the recorded bay: a hold light for an approaching or parked car, green only when its recorded phase permits release, and unlit again after the short release indication. A seek resolves these states from the destination frame, not from the previous playback frame. GT3 continues to use its existing pit controller and paddle.

Native regression: run `tools/ue_build/check_formula_pit_fixture.ps1` against a Windows Shipping package. It checks all 24 fixtures at each sampled phase of an eight-lap pit stop, including a backwards seek, their presence at the five-lap grid, and their absence from the GT3 grid. The render comparison uses the same empty-apron camera and seed with the preceding package. The solver DLL and packaged course assets are unchanged.
