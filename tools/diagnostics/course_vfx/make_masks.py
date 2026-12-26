"""Write docs/course-vfx/masks.json: where each yardstick is read, in the photos and in the fixed views.
A box is (x0, y0, x1, y1), a polygon is a list of points; both are fractions of the picture."""
import json
from pathlib import Path


def box(v):
    if isinstance(v, tuple):
        a, b, c, d = v; v = [(a, b), (c, b), (c, d), (a, d)]
    return [list(p) for p in v]


REF = {  # id: (file, views it is compared with, regions)
    "f3a": ("2018_Japanese_Formula_3_Championship_Sugo_41510654410_.jpg", "kerb,near", dict(road=(.42, .74, .97, .97), kerb=[(0, .78), (.23, .36), (.35, .18), (.40, .18), (.29, .36), (.24, .58), (.15, .97), (0, .97)], grass=(.15, .12, .30, .18), gravel=(.02, .20, .14, .36))),
    "f3b": ("2018_Japanese_Formula_3_Championship_Sugo_42602262444_.jpg", "kerb", dict(road=(.72, .70, .97, .95), kerb=[(.03, .74), (.10, .73), (.45, .97), (.22, .97)], grass=(.01, .88, .10, .98))),
    "sls": ("Green_Tec_Leon_SLS_2012_Super_GT_Sugo_free_practice.jpg", "kerb,near", dict(road=(.72, .45, .98, .60), kerb=[(.50, .10), (.60, .02), (.63, .02), (.62, .14), (.70, .22), (.58, .26), (.49, .20)], grass=(.72, .08, .97, .28))),
    "gt300": ("Group_GT300_car_2012_Super_GT_Sugo.jpg", "kerb,near", dict(road=(.80, .72, .98, .97), kerb=[(.30, .13), (.37, .13), (.41, .30), (.40, .48), (.30, .70), (.07, .97), (0, .97), (0, .93), (.22, .68), (.33, .45), (.34, .28)], grass=(.03, .30, .26, .60))),
    "maki": ("Maki_f101_20141115.JPG", "kerb", dict(road=(.80, .45, .98, .62), kerb=[(.12, .81), (.99, .92), (.99, .96), (.12, .86)], grass=(.30, .21, .70, .25))),
    "stand": ("Fisco-mainstand.jpg", "straight,near", dict(road=(.40, .74, .70, .95), road_shade=[(.01, .78), (.08, .78), (.26, .97), (.01, .97)], sky=(.02, .02, .45, .28))),
    "sf": ("Fuji_Speedway_start-finish.jpg", "straight,near", dict(road=(.35, .84, .90, .94), sky=(.02, .02, .55, .55), sky_low=(.22, .46, .42, .52), sky_high=(.30, .14, .60, .20))),
    "hp1": ("Fisco_hairpin1.jpg", "scenery,corner", dict(sky=(.02, .02, .98, .30), sky_high=(.30, .02, .66, .08), sky_low=(.10, .30, .50, .345), far=(.40, .39, .88, .43), near=(.02, .88, .60, .97), mid=(.01, .42, .28, .48), foliage=(.01, .42, .28, .48), grass=(.02, .88, .60, .97), road=(.30, .625, .60, .65))),
    "hp2": ("Fisco_hairpin2.jpg", "corner", dict(road=(.10, .67, .40, .69), gravel=(.45, .72, .72, .80), foliage=(.60, .38, .82, .44), grass=(.65, .46, .85, .49))),
    "dunlop": ("Fuji_Speedway_Dunlop_2023.jpg", "scenery,corner", dict(sky=(.02, .02, .98, .20), sky_high=(.60, .01, .98, .05), sky_low=(.35, .17, .55, .24), far=(.62, .30, .85, .36), mid=(.05, .34, .44, .48), foliage=(.05, .34, .44, .48), near=(.05, .74, .45, .80), gravel=(.05, .74, .45, .80), road=(.05, .67, .45, .70))),
    "sugo1": ("Sportsland_SUGO_1st_section_2012.jpg", "corner,scenery", dict(sky=(.02, .02, .70, .22), sky_high=(.10, .02, .60, .08), sky_low=(.35, .20, .70, .26), far=(.12, .32, .48, .38), road=(.22, .68, .40, .78), gravel=(.12, .84, .55, .94), grass=(.10, .54, .16, .60), foliage=(.01, .30, .10, .40))),
    "musashi": ("Suzuka-Circuit_Musashi-Chicane.jpg", "corner,scenery", dict(sky=(.02, .02, .98, .28), sky_high=(.02, .06, .16, .12), sky_low=(.30, .26, .55, .33), foliage=(.60, .34, .92, .43), mid=(.60, .34, .92, .43), road=(.10, .54, .22, .58), kerb=[(.24, .55), (.30, .60), (.36, .58), (.36, .575), (.28, .56), (.25, .51)], gravel=(.15, .74, .75, .86), grass=(.10, .63, .30, .655))),
    "scurve": ("Suzuka.s_curve.JPG", "corner,above", dict(road=(.10, .71, .35, .80), kerb=[(.34, .58), (.42, .54), (.49, .44), (.485, .42), (.41, .52), (.34, .56)], gravel=(.15, .35, .24, .52), grass=(.45, .28, .72, .36), foliage=(.16, .04, .60, .08))),
    "chic2": ("Suzukacircuit_2-chicane.jpg", "corner,scenery", dict(sky=(.02, .02, .98, .20), sky_high=(.20, .02, .90, .08), sky_low=(.30, .24, .60, .30), foliage=(.70, .24, .92, .32), road=(.12, .52, .22, .56), gravel=(.20, .64, .70, .76), grass=(.09, .47, .14, .50))),
    "r130": ("Suzukacircuit_130R.jpg", "corner,scenery", dict(sky=(.02, .02, .98, .16), sky_high=(.02, .02, .90, .06), sky_low=(.02, .16, .60, .195), far=(.72, .165, .98, .195), mid=(.08, .23, .32, .29), foliage=(.08, .23, .32, .29), gravel=(.10, .38, .35, .43), road=(.02, .53, .20, .56), near=(.60, .72, .85, .92), grass=(.60, .72, .85, .92))),
    "nipco": ("鈴鹿サーキット_20150726_-_panoramio.jpg", "corner,above,scenery", dict(sky=(.02, .02, .98, .28), sky_high=(.02, .02, .60, .08), sky_low=(.55, .28, .85, .33), far=(.02, .34, .20, .36), road=(.50, .69, .75, .73), kerb=[(.35, .60), (.60, .69), (.98, .775), (.98, .765), (.60, .68), (.36, .585)], gravel=(.10, .58, .22, .72), grass=(.60, .80, .90, .88))),
    "p6": ("鈴鹿サーキット_-_panoramio_6_.jpg", "corner,above", dict(road=(.40, .74, .75, .79), kerb=[(.20, .60), (.40, .67), (.53, .70), (.53, .69), (.40, .655), (.22, .585)], gravel=(.45, .61, .80, .67), grass=(.55, .82, .90, .88))),
    "t1": ("第1コーナー_-_panoramio.jpg", "near", dict(road=(.30, .55, .80, .95), line=(.45, .60, .75, .90), grass=(.60, .32, .80, .42))),
    "exit": ("鈴鹿サーキット_-_panoramio_12_.jpg", "near,kerb", dict(road=(.20, .80, .85, .97), kerb=[(.01, .73), (.44, .49), (.48, .49), (.05, .79), (0, .79)], grass=(.12, .58, .35, .62))),
    "aerial": ("Sportsland_SUGO_27169582042_.jpg", "ridge", dict(foliage=(.40, .82, .75, .97), mid=(.30, .18, .60, .30))),
}
GAME = {  # fixed view: (groups of photos it is compared with, regions)
    "road": ("corner,above,kerb,near", dict(road=(.30, .78, .42, .95), line=[(.52, .75), (.56, .75), (.53, .97), (.47, .97)], offline=(.32, .78, .42, .95), kerb=[(.63, .37), (.67, .42), (.665, .57), (.625, .57), (.65, .43), (.61, .38)], grass=(.70, .52, .82, .75), gravel=(.45, .325, .62, .345), foliage=(.31, .13, .42, .19), far=(.02, .02, .40, .05))),
    "edgehairpin": ("kerb,near", dict(road=(.05, .60, .22, .95), kerb=[(.0, .33), (.22, .42), (.42, .64), (.68, .98), (.47, .98), (.36, .72), (.20, .47), (0, .36)], gravel=(.60, .40, .95, .60))),
    "edgelast": ("kerb,near", dict(runoff=(.20, .75, .45, .95), kerb=[(.95, .20), (.99, .19), (.94, .32), (.70, .98), (.50, .98), (.88, .34)], gravel=(.05, .55, .35, .65), road=(.80, .75, .98, .95), grass=(.40, .05, .75, .10))),
    "edgefast": ("near", dict(runoff=(.10, .55, .45, .95), gravel=(.45, .28, .80, .45))),
    "gravelexit": ("near,corner", dict(runoff=(.05, .80, .35, .97), gravel=(.25, .63, .60, .75), sky=(.02, .02, .98, .10), grass=(.60, .40, .95, .50))),
    "hairpin": ("corner,scenery", dict(road=(.45, .72, .70, .85), kerb=[(.02, .655), (.35, .675), (.62, .80), (.80, .98), (.72, .98), (.55, .82), (.30, .70), (.02, .67)], gravel=(.55, .64, .80, .72), foliage=(.55, .20, .66, .30), far=(.40, .02, .80, .10), near=(.02, .88, .18, .97), grass=(.02, .88, .18, .97))),
    "fast": ("corner,scenery", dict(road=(.20, .70, .50, .95), kerb=[(0, .43), (.40, .70), (.72, .98), (.63, .98), (.36, .72), (0, .45)], runoff=(.45, .65, .60, .75), gravel=(.45, .54, .65, .62), foliage=(.40, .20, .58, .32), sky=(.02, .0, .98, .10), sky_high=(.75, .01, .95, .03), sky_low=(.10, .10, .22, .13), far=(.20, .155, .34, .19), mid=(.40, .20, .58, .32), near=(.65, .60, .72, .66), grass=(.60, .38, .72, .43))),
    "local-turn1": ("corner,scenery,kerb", dict(road=(.02, .80, .30, .95), kerb=[(.0, .54), (.30, .75), (.58, .98), (.48, .98), (.26, .77), (0, .57)], grass=(.40, .65, .70, .85), far=(.40, .08, .70, .15), sky=(.02, .01, .20, .05))),
    "gate": ("corner,straight,kerb", dict(road=(.30, .80, .50, .95), line=(.36, .66, .42, .72), offline=(.18, .76, .26, .82), kerb=[(.79, .43), (.80, .55), (.55, .98), (.44, .98), (.76, .55)], grass=(.75, .80, .98, .95), sky=(.02, .02, .20, .05), far=(.35, .07, .55, .11), road_shade=(.52, .545, .66, .56))),
    "rig1": ("corner,above", dict(road=(.05, .68, .25, .72), kerb=[(.25, .69), (.55, .56), (.72, .52), (.72, .535), (.55, .585), (.26, .72)], grass=(.35, .82, .55, .95), far=(.40, .06, .75, .14))),
    "rig8": ("near,kerb", dict(road=(.05, .66, .22, .82), kerb=[(.02, .635), (.98, .565), (.98, .59), (.02, .66)], runoff=(.30, .505, .60, .535), gravel=(.30, .46, .60, .49))),
    "rig13": ("straight", dict(road=(.10, .72, .70, .82), grass=(.60, .85, .97, .95))),
    "stands": ("scenery,straight", dict(road=(.70, .80, .95, .95), grass=(.25, .70, .55, .85), kerb=[(.95, .48), (.99, .48), (.92, .62), (.50, .98), (.43, .98), (.86, .64)], sky=(.02, .02, .98, .13), sky_high=(.42, .01, .55, .04), sky_low=(.50, .18, .60, .20), far=(.45, .22, .75, .26), foliage=(.21, .27, .28, .32), near=(.25, .70, .55, .85))),
    "woodfast": ("scenery", dict(road=(.02, .75, .10, .95), gravel=(.30, .60, .50, .70), foliage=(.60, .20, .78, .32), mid=(.60, .20, .78, .32), far=(.10, .145, .24, .17), sky=(.02, .01, .98, .08), sky_high=(.40, .005, .55, .02), near=(.45, .45, .55, .50), grass=(.45, .45, .55, .50))),
    "woodridge": ("scenery,corner", dict(road=(.45, .72, .70, .85), gravel=(.55, .64, .80, .72), far=(.35, .02, .70, .10), foliage=(.55, .20, .66, .30))),
    "meadow": ("scenery,straight", dict(road=(.40, .60, .58, .95), grass=(.10, .70, .22, .80), sky=(.02, .02, .98, .12), sky_high=(.35, .02, .50, .05), sky_low=(.60, .16, .75, .18), far=(.62, .20, .80, .225), foliage=(.60, .25, .75, .29), mid=(.60, .25, .75, .29), near=(.10, .70, .22, .80))),
    "marshal": ("straight,scenery", dict(road=(.01, .80, .10, .97), grass=(.40, .75, .80, .95), sky=(.02, .02, .98, .20), sky_high=(.10, .02, .30, .06), sky_low=(.25, .33, .38, .35), far=(.25, .36, .55, .39), near=(.40, .75, .80, .95))),
    "back": ("straight,scenery", dict(road=(.10, .80, .30, .97), grass=(.50, .72, .80, .85), sky=(.02, .02, .70, .08), far=(.30, .20, .70, .26), mid=(.45, .26, .60, .30), foliage=(.45, .26, .60, .30), near=(.50, .72, .80, .85))),
}
# corrections after looking at the drawn regions
REF["chic2"][2].update(road=(.24, .545, .50, .575), grass=(.01, .88, .12, .98), sky_low=(.30, .21, .60, .245))
REF["dunlop"][2].update(sky=(.35, .02, .98, .15), sky_low=(.40, .14, .55, .18), far=(.62, .255, .80, .31), mid=(.08, .28, .46, .42), foliage=(.08, .28, .46, .42), road=(.76, .46, .88, .50)); del REF["dunlop"][2]["gravel"]
REF["exit"][2].update(kerb=[(0, .74), (.28, .60), (.46, .49), (.48, .485), (.30, .63), (.05, .79), (0, .79)], grass=(.15, .53, .30, .56))
REF["f3a"][2].update(kerb=[(0, .78), (.17, .46), (.22, .46), (.20, .60), (.15, .97), (0, .97)])
REF["nipco"][2].update(road=(.50, .735, .62, .76))
REF["r130"][2].update(road=(.02, .56, .12, .60), far=(.85, .165, .98, .195))
REF["scurve"][2].update(kerb=[(.34, .587), (.40, .566), (.466, .495), (.491, .442), (.485, .423), (.45, .487), (.39, .542), (.335, .574)])
REF["sf"][2].update(sky=(.02, .02, .50, .40))
REF["sls"][2].update(road=(.80, .45, .98, .60))
REF["stand"][2].update(road=(.55, .72, .72, .90))
REF["t1"][2].update(grass=(.75, .44, .97, .48))
REF["maki"][2]["road_shade"] = (.02, .665, .09, .69)
REF["cross"] = ("Suzukacircuit_multi-level-crossing.jpg", "shade,scenery", dict(road=(.80, .78, .87, .84), road_shade=(.44, .555, .66, .585), foliage=(.42, .20, .60, .30), grass=(.05, .75, .40, .92)))
GAME["rig8"][1].update(road_shade=(.44, .89, .52, .90))
GAME["back"][1].update(road=(.10, .85, .30, .97))
GAME["edgelast"][1].update(gravel=(.02, .42, .25, .50))
GAME["fast"][1].update(road=(.08, .75, .30, .95), kerb=[(0, .425), (.25, .545), (.45, .70), (.72, .97), (.65, .98), (.42, .73), (.22, .565), (0, .45)], runoff=(.55, .72, .65, .78), near=(.48, .38, .58, .42), grass=(.48, .38, .58, .42))
GAME["gate"][1].update(road=(.30, .80, .42, .95))
HP = [(0, .645), (.33, .655), (.55, .73), (.70, .86), (.79, .98), (.73, .98), (.64, .86), (.50, .74), (.30, .685), (0, .675)]
GAME["hairpin"][1].update(road=(.32, .78, .52, .92), kerb=HP); GAME["woodridge"][1].update(road=(.32, .78, .52, .92), kerb=HP)
GAME["local-turn1"][1].update(kerb=[(0, .54), (.18, .65), (.36, .79), (.58, .97), (.50, .98), (.32, .81), (.14, .655), (0, .57)], grass=(.50, .62, .75, .82))
GAME["meadow"][1].update(grass=(.70, .70, .90, .85), near=(.70, .70, .90, .85))
GAME["rig1"][1].update(road=(.05, .68, .22, .72), kerb=[(.25, .69), (.40, .635), (.55, .59), (.72, .545), (.72, .56), (.55, .61), (.40, .655), (.27, .715)])
GAME["rig13"][1].update(road=(.10, .60, .60, .72))
GAME["rig8"][1].update(kerb=[(0, .595), (.98, .535), (.98, .555), (0, .625)])
GAME["stands"][1].update(kerb=[(.955, .49), (.975, .49), (.95, .60), (.85, .73), (.50, .98), (.44, .98), (.78, .75), (.90, .63)], road=(.78, .85, .95, .97), sky_low=(.28, .15, .42, .175))
GAME["woodfast"][1].update(near=(.70, .37, .80, .42), grass=(.70, .37, .80, .42))
out = [dict(id=k, kind="ref", view=v[1], file=v[0], regions={n: box(p) for n, p in v[2].items()}) for k, v in REF.items()]
out += [dict(id=k, kind="game", view=v[0], file=f"m3_{k}.png", regions={n: box(p) for n, p in v[1].items()}) for k, v in GAME.items()]
Path("docs/course-vfx/masks.json").write_text(json.dumps(dict(images=out), ensure_ascii=False, indent=1), "utf-8")
