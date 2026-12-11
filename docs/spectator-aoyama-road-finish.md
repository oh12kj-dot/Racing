# Aoyama pavement, kerbs and road verges

Aoyama is fictional. Fuji's official
[TGR-approach photograph](https://www.fsw.tv/guide/facility/image/TGR-Corner.jpg)
and [main straight](https://www.fsw.tv/guide/facility/image/guide_home.jpg) are
look references, not texture sources. [Fuji's resurfacing notice](https://www.fsw.tv/freeinfo/pdf-cms/b7ab64c574722ff8732bfa7bfd52f85581fe6934.pdf#page=1)
shows the difference between newer dark pavement and older weathered pavement
under the same trackside camera. In the TGR photo, the foreground has fine
aggregate with soft irregular darker wear rather than clean black strips.
Paint edges are hard overall, with uneven exposure at close range. Grass and
exposed aggregate read as separate, roughly matte surfaces. Those differences
guide Aoyama's road finish, not any site-specific painted logo or geometry.

## Build and validate

1. Source tools/ue_python/bake_aoyama_aggregate.py generates an original
   seamless linear RGB8 map (1024 square by default); no third-party photo pixels.
   Output build/aoyama-road-art-20261211/T_AoyamaAggregate.png.
2. Run tools/ue_python/build_aoyama_surfaces.py in the staged Unreal Editor.
   It stores mask-compressed mipmapped texture and shared master under
   /Game/Spike/Materials/Aoyama (already in the recursive AlwaysCook folder).
   Success report build/aoyama-road-art-20261211/editor.json. Recook.
3. Runtime TrackMesh.cpp selects this optional parent only for road-related
   sections. No shell/race solver data, physical mesh, curb dimensions or
   collision changed. Asset sampling is fixed at two wrapped lookups at
   differently orientated scales, no dynamic placement or procedural
   per-pixel time noise. The one rubber overlay fades to the asphalt color
   projection and does not cast shadows.
4. Shipping -SimAppNoAoyamaSurface provides the baseline on an identical
   camera. Verify SIMAPP aoyama_surface textured=1 in enabled runtime; inspect
   edgehairpin, edgelast and a broadcast angle at the same replay time.
   Look for visible grain close up, stable visual grain with motion, dry matte
   sheen (not glitter), slight red/white wear, and old opaque rubber-strip
   edges no longer visible. Do not infer driving grip from the new visual art.


## D3D candidate review

The staged 1600×900 edgefast and edgehairpin shots show continuous, non-checker
aggregate on asphalt, concrete/gutter and gravel, and the stands shot shows
mottled verge from the wider broadcast angle. Hairpin asphalt is darker than
its very light escape/runoff and has the dry diffuse appearance seen in the
Fuji reference. The red kerb remains paler in strong direct sun than the
real-paint reference; older kerb scuff geometry can still show individual
marks at extreme close angles. This is a visual approximation, not a material
scan or a change to road grip. The procedural texture reproduced byte-for-byte
on a second bake.
