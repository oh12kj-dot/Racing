# Symmetric local no-compression choice (first ROAD isolation)

Each driver owns the road strip it is physically occupying and may keep it only while its own ordinary launch guide would measurably close the lateral margin to a genuinely nearby parallel driver. Same algorithm on both sides: use fresh relative station, actual lateral position, speed and yaw; evaluate each vehicle at a shared time; detect whether the ego's own projected motion makes the separation fail but preserving its current outward/tangent motion would not. The follower cannot waive an existing braking bound or reserve an entire lane; retaining cannot be selected when even the retained guide overlaps the peer or paint. The neighbor's planned trajectory, role, identity/rank and private data never select the choice. Actual actuation would need exact route retention, terminal/release route and tyre/escape qualification. This version is read-only.

This is not V51: V51 displaced the global pre-merge blend over a distance regardless of partners, whereas this shadow is evaluated only on a paired local conflict and can release when a specific peer recedes even while inside the global blend. On the same 766c86da ROAD 45s controls, read-only results:

| seed | current unmerged with visible adjacent peer | own guide newly limits space | retaining passes brief paint+peer screen |
|---:|---:|---:|---:|
| 42 | 396 | 45 | 9 |
| 57631 | 424 | 11 | 0 |
| 88579 | 442 | 2 | 0 |

The strongest contiguous episode is #23→#17 in R5 seed42, s302.006→318.792, six 0.1s checks. Stock predicted lateral margin drops from −0.116m to −0.673m (before recovering slightly); held path stays +0.045–0.179m from the same short bounded peer screen, shifts route 1.26–1.78m and leaves ≥2.66m modeled paint reserve. In actual baseline state, the challenger is tracking within 0.04–0.26m of its published guide and not braking yet. This supports considering a separate path, not claiming a guaranteed overtake. At s322.233 the local veto ends, with #17 already ~2.49m behind and falling back ~20.95km/h faster; by s336 transverse closeness remains, but gap is ~−5.43m at ~−29.19km/h versus #23. The same pair naturally ceases to constrain a convergence while the global blend is still underway.

A later own-closure against #14 cannot be carried by simply lingering on the original hold: short peer reserve is already negative by s383.517. No permanent ownership claim, immediate snap back to the solo line, ranking change or release based only on a fixed time/distance is justified. A future production seam would latch the exact physically selected lateral object before interaction, publish it unchanged to steering, and permit release only into a steering-continuous successor with the same paint, occupancy, route-local speed cap and lawful independent escape. It must continue to allow observed driver mistakes without engineering repeatable blocked traffic. Past V51's all-field risk is not assumed to apply to a selective takeover, but this short screening is not sufficient to actuate one.

RACING_PARALLEL_RIGHTS_TRACE=1 native parallel766-R5-{42,57631,88579}; postprocessor parallel_analyze.py in observer scratch. All 45s physics+pedal trace bytes exactly match the corresponding 766c86da controls. Mirror/release deterministic fixture passes. No operator changes, full actuated comparison, push or deploy.
