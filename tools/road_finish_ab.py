"""Native ROAD A/B: player I key, not the ungraded roadcabin inspection camera.

python tools/road_finish_ab.py PACKAGE NEW_OUTPUT_DIR [--exterior] [--native4k]
python tools/road_finish_ab.py PACKAGE NEW_OUTPUT_DIR --catalog [--native4k]
python tools/road_finish_ab.py PACKAGE NEW_OUTPUT_DIR --body-audit [--native4k]
python tools/road_finish_ab.py PACKAGE NEW_OUTPUT_DIR --face-fit
python tools/road_finish_ab.py PACKAGE NEW_OUTPUT_DIR --new-four [--native4k]
"""
import argparse
import ctypes
from pathlib import Path
import re
import subprocess
import sys

FAMILIES = ("A90", "RZ34", "S650", "G87", "982")
ALL_FAMILIES = FAMILIES + ("R8 4S", "R35", "FL5", "ZN8")
ADDED_FAMILIES = ("Corvette ZR1", "Camaro ZL1 1LE", "Aston Martin DB11 AMR", "Maserati MC20",
                  "Ferrari 296 GTB", "McLaren 765LT", "Lamborghini Revuelto", "Dodge Charger R/T 1970")
FULL_ROAD = ALL_FAMILIES + ADDED_FAMILIES
LEGACY = "SimAppRoadStockFinish"


def slots_for(app, families=FAMILIES):
    lib = ctypes.CDLL(str(app / "RaceSpectator/Binaries/Win64/sim_ffi.dll"))
    family = lib.sim_road_family_for_slot
    family.argtypes, family.restype = [ctypes.c_uint32], ctypes.c_uint32
    grid = [family(i) for i in range(24)]
    ids = set(grid)
    if (len(ids) not in (len(FAMILIES), len(ALL_FAMILIES), len(FULL_ROAD))
            or ids != set(range(len(ids))) or len(ids) < len(families)):
        raise RuntimeError(f"Unexpected roster: {grid}")
    if len(ids) == len(FULL_ROAD) and (grid[-1] != 9 or grid.count(9) != 1):
        raise RuntimeError(f"Expected one Corvette ZR1, starting last: {grid}")
    return [grid.index(i) + 1 for i in range(len(families))]


# Physically positioned, approximate reference angles only. See
# docs/road-face-reference-fit.md for source photographs, assumptions,
# and units. Do not put these in the real player or director cameras.
PHOTO_FIT = (
    (980.93, 100.47, -0.07, 71.92, 38.62),
    (644.96, 142.20, -1.10, 71.62, 22.26),
    (650.00, 168.00, 0.45, 71.69, 20.20),
    (990.00, 81.91, -1.12, 71.75, 38.90),
    (1004.59, 141.03, 1.88, 71.45, 39.77),
    (656.01, 115.91, -1.27, 71.84, 22.80),
    (857.29, 159.77, -0.32, 71.39, 32.60),
    (954.36, 88.07, 0.03, 71.88, 37.32),
    (1292.73, 95.04, -0.23, 71.73, 53.80),
)
def script(slots, preset, exterior, *, catalog=False, body_audit=False, photo_fit=False, new_four=False):
    if photo_fit:
        body_audit = True
    if body_audit:
        catalog = exterior = True
    ops = ["pause", "waitframes:125", "displaymode:borderless", "resolution:" + preset,
           "wait:.6", "seek:1", "key:Tab", f"select:{slots[0]}", "key:I", "wait:.5", "resstate:pass"]
    # No venueview operation while inside: this preserves the real I-camera
    # eye, 15.4 mm focal length, shadow curve and near clipping plane.
    for i, slot in enumerate(slots, 1):
        ops += [f"select:{slot}", "wait:.52", f"cabinstate:pass_{i}", f"shot:pass_{i}"]
    # Actual player look axes: -20.02 degrees yaw and -11.6 pitch.
    # Do this once, after saving all unmodified passenger views.
    ops += ["cabinmouse:-91,58", "wait:.32"]
    for i, slot in enumerate(slots, 1):
        ops += [f"select:{slot}", "wait:.52", f"cabinstate:dash_{i}", f"shot:dash_{i}"]
    if catalog:
        if len(slots) != len(ALL_FAMILIES) or not exterior:
            raise ValueError("The full catalog requires nine families and exterior views")
        # Cumulative freelook relative to the dash pose. These are also
        # real passenger-camera views. Reverse the yaw for the RHD pair.
        for i, look in enumerate(("-26,-11", "0,18", "234,0", None), 6):
            if look:
                ops.append("cabinmouse:" + look)
            ops += [f"select:{slots[i-1]}", "wait:.52", f"shot:oem_cabin_{i}"]
    if exterior:
        ops += ["key:I", "wait:.3"]
        for i, slot in enumerate(slots, 1):
            ops += [f"select:{slot}"]
            for angle in ("roadfront", "roadside", "roadrear"):
                ops += ["venueview:" + angle, "wait:.52", f"shot:{angle}_{i}"]
    if catalog:
        # Keep the preceding forty-nine angles at their exact existing
        # timestamps. Head-on checks are appended, not interleaved.
        elevations = list(enumerate(slots[5:], 6))
        if body_audit:
            # Keep the original catalog a prefix; complete both elevations
            # for the original five cars without changing the locked clock.
            elevations += list(enumerate(slots[:5], 1))
        for i, slot in elevations:
            ops.append(f"select:{slot}")
            for side in ("front", "rear"):
                ops += ["venueview:roadsquare" + side, "wait:.52", f"shot:{side}_square_{i}"]
    if new_four:
        for i, slot in enumerate(slots, 1):
            ops.append(f"select:{slot}")
            for side in ("front", "rear"):
                ops += ["venueview:roadsquare" + side, "wait:.52", f"shot:{side}_square_{i}"]
    if photo_fit:
        for i, (slot, pose) in enumerate(zip(slots, PHOTO_FIT, strict=True), 1):
            rig = ",".join(f"{value:.2f}" for value in pose)
            ops += [f"select:{slot}", f"venueview:roadphoto,{rig}", "wait:.57", f"shot:photo_{i}"]
    return ";".join(ops + ["quit"])


def capture(app, path, ops, legacy, native4k, *, isolate_road=False):
    path.mkdir(parents=True, exist_ok=False)
    args = ["-SimAppRoad", "-SimAppLaps=5", "-SimAppVenueWalls", "-RenderOffscreen",
            "-unattended", "-NoCrashDialog", "-nosound", "-Windowed",
            f"-UserDir={path / 'user'}", f"-SimAppOut={path}", "-SimAppSeed=1812594824",
            "-SimAppPreroll=2", "-SimAppSeconds=14",
            f"-SimAppCockpitMouseReport={path / 'camera.txt'}",
            f"-SimAppResolutionReport={path / 'raster.txt'}"]
    if native4k:
        args += ["-SimAppResolutionTestDesktop"]
    if isolate_road:
        args += ["-SimAppRoadPhotoIsolate"]
    if legacy:
        args += ["-" + LEGACY]
    exe = str(app / "RaceSpectator.exe")
    command = subprocess.list2cmdline([exe] + args) + ' -ExecCmds="t.MaxFPS 30" -SimAppScript="' + ops + '"'
    (path / "command.txt").write_text(command + "\n", encoding="utf-8")
    startup = subprocess.STARTUPINFO()
    startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow = subprocess.SW_HIDE
    subprocess.run(command, executable=exe, cwd=app, startupinfo=startup, timeout=300, check=True)


def check(path, ops, expected, families=FAMILIES):
    from PIL import Image, ImageStat
    state = (path / "camera.txt").read_text(encoding="utf-8")
    raster = (path / "raster.txt").read_text(encoding="utf-8").strip()
    print(path.name, raster)
    for value in ("viewport=", "render=", "view="):
        if value + expected not in raster:
            print("NOTE: inspect actual raster before making native-resolution claims:", raster)
            break
    views = re.findall(r"(pass_\d|dash_\d) mode=(\d) capture=(\d).*?yaw=(\S+) pitch=(\S+)\s+frame=(\d+)", state)
    if len(views) != 2 * len(families):
        raise RuntimeError(f"Missing cockpit states: {state}")
    for key, mode, cap, yaw, pitch, frame in views:
        if mode != "1" or cap != "1" or frame != "60":
            raise RuntimeError(f"Unexpected passenger camera or time: {key} {mode} {cap} {frame}")
        target = (0., 0.) if key.startswith("pass") else (-20.02, -11.6)
        if abs(float(yaw) - target[0]) > .01 or abs(float(pitch) - target[1]) > .01:
            raise RuntimeError(f"Unexpected look: {key} {yaw} {pitch}")
    keys = re.findall(r"shot:([^;]+)", ops)
    sizes = []
    for k in keys:
        with Image.open(path / f"m3_{k}.png") as image:
            sizes.append(image.size)
            if k.startswith(("pass_", "dash_")):
                w, h = image.size
                # Diagnostic only: lower cabin region, not a physical light meter.
                stats = ImageStat.Stat(image.crop((.174*w, .536*h, .905*w, .855*h)).convert("L"))
                print(f"{families[int(k.rsplit('_', 1)[1])-1]} {k}: median {stats.median[0]} "
                      f"Y<=8 {100*sum(stats.h[:9])/stats.count[0]:.2f}%")
    if len(set(sizes)) != 1:
        raise RuntimeError(f"Mismatch in output image dimensions: {sizes}")
    print(len(keys), "PNGs,", sizes[0])
    return views, raster, sizes


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("package", type=Path)
    cli.add_argument("output", type=Path)
    cli.add_argument("--exterior", action="store_true")
    cli.add_argument("--nine", action="store_true", help="Require all nine Road Sport families.")
    cli.add_argument("--catalog", action="store_true",
                     help="Single production pass: all nine families, 57 views; no legacy comparison.")
    cli.add_argument("--body-audit", action="store_true",
                     help="Catalog plus square front/rear views for the first five cars (67 stills).")
    cli.add_argument("--face-fit", action="store_true",
                     help="Full body audit plus nine approximate photo-perspective views (76 stills).")
    cli.add_argument("--new-four", action="store_true",
                     help="Single production pass: four newest cars, 28 cabin/exterior views.")
    cli.add_argument("--native4k", action="store_true")
    cli.add_argument("--dry-run", action="store_true", help="Check DLL roster and print commands only.")
    args = cli.parse_args()
    app = args.package.resolve(strict=True)
    out = args.output.resolve()
    catalog = args.catalog or args.body_audit or args.face_fit
    if args.new_four and (catalog or args.nine):
        cli.error("--new-four is a separate inspection from the legacy catalog")
    families = ADDED_FAMILIES if args.new_four else ALL_FAMILIES if args.nine or catalog else FAMILIES
    slots = slots_for(app, FULL_ROAD)[len(ALL_FAMILIES):] if args.new_four else slots_for(app, families)
    print(dict(zip(families, slots)))
    ops = script(slots, "4k" if args.native4k else "1080p",
                 args.exterior or catalog or args.new_four, catalog=catalog, body_audit=args.body_audit,
                 photo_fit=args.face_fit, new_four=args.new_four)
    if args.dry_run:
        print(ops)
        return
    expected = "3840x2160" if args.native4k else "1920x1080"
    if out.exists():
        sys.exit("Select a fresh output directory; the inspection never overwrites prior frames.")
    if catalog or args.new_four:
        capture(app, out, ops, False, args.native4k, isolate_road=args.new_four)
        _, raster, sizes = check(out, ops, expected, families)
        dimensions = tuple(map(int, expected.split("x")))
        valid_raster = all(field + expected in raster for field in ("viewport=", "render=", "view="))
        count = 28 if args.new_four else 76 if args.face_fit else 67 if args.body_audit else 57
        if not valid_raster or sizes != [dimensions] * count:
            sys.exit(f"Full catalog requires {count} native-resolution stills.")
        return
    import mmap
    with (app / "RaceSpectator/Binaries/Win64/RaceSpectator-Win64-Shipping.exe").open("rb") as f:
        with mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as binary:
            if binary.find(LEGACY.encode("utf-16le")) < 0:
                raise RuntimeError("This package does not implement the stock finish comparison flag")
    for name in ("stock", "candidate"):
        capture(app, out / name, ops, name == "stock", args.native4k)
    if check(out / "stock", ops, expected, families) != check(out / "candidate", ops, expected, families):
        sys.exit("A/B frame, camera state or viewport mismatch")
    print("Same paused player camera angles and frame for each family in both runs.")


if __name__ == "__main__":
    main()
