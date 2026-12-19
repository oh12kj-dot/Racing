# DB11 AMR side pressings: side and separate rear-quarter camera
Scope: 2019 Aston Martin DB11 AMR, driver-side door, on the non-Corvette candidate. Not an Unreal/desktop acceptance or a claim about another trim.

## References and method
- [Driver side, same car #2](https://www.astonmartinofgreenwich.com/imagetag/6141/2/l/Used-2019-Aston-Martin-DB11-AMR.jpg).
- [Rear three-quarter, same car #4](https://www.astonmartinofgreenwich.com/imagetag/6141/4/l/Used-2019-Aston-Martin-DB11-AMR.jpg); separate view not used to set the wall spline or handle chart. The existing two camera solves were wheel registered, not adjusted to the door. #4 was already used for the independent rear roof work.
- The side was digitized at 1320x880. The finite projection and manual pixel selection have non-negligible error. A location from one photo inferred on existing model surface is **not** an OEM-dimensional measurement. The sill is a clearer feature on #2 and is not scored on #4.
- In the old mesh the two side cuts were straight lines with the same 6.6 cm forward lean towards the top. There was no lower closure; a 9.2 cm line separate from the door represented its handle.
- New rear closure curves about 24.5 cm *forward towards the sill* (-74.3 -> -49.84 cm). Formed front and rear perimeter, full sill, drawn metal return and approximately 17 cm flush handle/lever use a single continuous side sheet. The upper shut lines cross the shoulder to the stock glazing bond. This commit does not change the actual DB11 glass or roof geometry or the MC20 meshes.

Run from the root: `python tools/audit_db11_door.py`. RMS nearest projected contour distances, not imagery or full-outline scores; photos in original pixel units:
|view|feature|samples|baseline|candidate|
|---|---|---:|---:|---:|
|side #2 fit|aft / fore edge|9 each|49.58 / 29.55|2.40 / 1.00|
|side #2 fit|sill|5|absent|0.20|
|side #2 fit|handle centre|1|18.60|0.50|
|rear-quarter #4|aft / fore edge|9 / 8|21.60 / 10.25|12.11 / 3.19|
|rear-quarter #4|handle centre|1|24.03|15.25|

## Staging limits
The #4 handle remains about 10 pixels left and 12 pixels low; the aft shoulder contour still has visible error in this view. The glossy side contour, beltline and camera registration are coupled. Do not move the entire belt from the side fit. Recheck the shell with wheel-registered photo #3 and its actual photographed body occlusion and camera roll; do not use service/ocean-trim side shots as AMR. The cheaper standalone C++17 API stub/planar witness exercised both mirrored panel and shoulder meshing paths, nonzero normals/triangles; not an Unreal compile, collision sweep or packaged-render assertion. The wall is 4,617 vertices per side, shoulder 1,224; native LOD/first-frame performance and shading are still release gates. The new surfaces use the original wall and shoulder envelope; inset depths (.18 cm seam/.55 cm well) are representations, not measurements from a caliper.

Next serialized Unreal witness: same paint and focal length, native side/front and aft three-quarter against old clip and these references, panel continuity with gill/door/rocker and roof, wheel/tire/cabin regression. Also capture through-windscreen, cluster/hand/wheel extreme poses and rear-quarter roof on the combined DB11 glazing + steering + binnacle, not a substitute render of individual changes. No push or desktop installation on static evidence alone.
