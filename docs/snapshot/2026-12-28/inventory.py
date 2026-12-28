from pathlib import Path
from collections import Counter, defaultdict, deque
import csv
import re

OUT = Path("docs/snapshot/2026-12-28")
CRATES = "sim-session sim-core sim-driver sim-race sim-vehicle sim-line sim-track sim-math".split()
DECL = re.compile(r"(?m)^[ \t]*((?:#\[[^\n]*\]\s*)*)(?:pub(?:\([^)]*\))?\s+)?(struct|enum|type)\s+(\w+)\b([^;{(\n]*)([{(;=])")
ITEM = re.compile(r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?(\w+)\s*:\s*(.*)$")
WORD = re.compile(r"\b[A-Za-z_]\w*\b")
PAIR = {"[": "]", "(": ")", "{": "}", "<": ">"}

def parts(source, separator=","):
    stack = []
    start = 0
    for i, char in enumerate(mask_comments(source)):
        if char in PAIR:
            stack.append(PAIR[char])
        elif stack and char == stack[-1]:
            stack.pop()
        elif char == separator and not stack:
            yield source[start:i].strip()
            start = i + 1
    if source[start:].strip():
        yield source[start:].strip()

def block(source, start, close):
    depth = 1
    for end in range(start, len(source)):
        if source[end] == close:
            depth -= 1
            if not depth:
                return source[start:end]
        elif PAIR.get(source[end]) == close:
            depth += 1
    raise ValueError(source[start:start+120])

def mask_comments(text):
    return re.sub(r"(?m)//[^\n]*|(?s:/\*.*?\*/)", lambda m: re.sub(r"[^\n]", " ", m[0]), text)

def fields(body, kind, opening):
    for i, part in enumerate(parts(body)):
        docs = " ".join(re.findall(r"(?m)^\s*///\s*(.*)", part))
        bare = re.sub(r"(?m)^\s*#\[[^\n]*\]\s*", "", mask_comments(part)).strip()
        if not bare:
            continue
        bare = " ".join(bare.split())
        if kind == "enum":
            name = WORD.match(bare)[0]
            payload = bare[len(name):].strip()
            if payload[:1] in ("(", "{"):
                for field, typ, desc in fields(payload[1:-1], "struct", payload[0]):
                    yield name + "." + field, typ, desc or docs
            else:
                yield name, "（単位 variant）", docs
        elif opening == "{":
            match = ITEM.fullmatch(bare)
            if not match:
                raise ValueError(bare)
            yield match[1], match[2], docs
        else:
            yield str(i), re.sub(r"^pub(?:\([^)]*\))? ", "", bare), docs

defs = defaultdict(list)
sources = {}
for crate in CRATES:
    for file in sorted((Path("crates") / crate / "src").rglob("*.rs")):
        if file.stem.endswith("_tests") or file.stem == "tests":
            continue
        text = file.read_text(encoding="utf-8")
        masked = re.sub(r"(?m)//[^\n]*|(?s:/\*.*?\*/)", lambda m: re.sub(r"[^\n]", " ", m[0]), text)
        sources[crate, file] = masked
        for m in DECL.finditer(masked):
            attr, kind, name, generics, opening = m.groups()
            if "cfg(test)" in attr or (kind != "type" and opening == "="):
                continue
            if kind == "type" and opening != "=":
                continue
            start = m.end()
            if opening == "=":
                body = [("alias", masked[start:].split(";", 1)[0].strip(), "")]
            elif opening == ";":
                body = [("—", "（単位型）", "")]
            else:
                content = block(masked, start, PAIR[opening])
                body = list(fields(text[start:start+len(content)], kind, opening))
            defs[name].append((crate, file, name, masked.count("\n", 0, m.start(2))+1,
                               tuple(body), frozenset(WORD.findall(" ".join(re.findall(r"derive\((.*?)\)", attr))))))

A_TYPES = set("""Pb2Config Track TrackSegment VehicleParams EngineParams SteeringParams BrakeParams
SuspensionParams AeroParams TyreParams GearboxParams PitLaneDef PitRules RacingLine ProfileFamily
HandlingMap VenueWalls VenueSurfaces PitLine PerformanceEnvelope AttackOptions ConsumablesConfig
VehicleSpecFile PitCallPolicy LateralGains GainRow WheelParams BrakeCurve RaceConfig StrategyArm
VenueWall VenueWallStrip TrackSection TrackFrame LineSample LinePoint ProfileSample""".split())
A_SESSION = set("pit_def rules arm road_grid compound_id incident_flags spectator_stall_review".split())
A_WORLD = set("""track surface_condition venue_walls divider_recovery venue_surfaces racing_line
spec_lines car_line aero_wake_enabled wake_drag_reduction wake_trail traffic_avoidance_enabled
attack_options combined_slip line_tracking_enabled optimal_lines_enabled baked_dive_bonus_disabled
spectator_planning_grip pressure_hold_enabled tyre_skill_enabled flat_out_straights_enabled
pit_return_check_enabled gap_law_braking_avoidance corner_mistakes_enabled mistake_press_size_k
mistake_not_breakdown loss_mode late_brake_mode hot_wide pl_by_grip abort_ahead_free attack_own
abort_nose_ahead_free meet_margin meet_jump_guard dive_inside_hold own_lead_kb own_pred_fix
own_cf follow_gap_fix start_lanes tow_look racecraft_parts overlap_track abort_feasible
brake_with_lead setup_apex_end setup_lead_relative consumables families car_family pit_lines
car_pit_line blind_for_tests""".split())
A_DRIVER = set("""envelope centre_grid road_grid grid_peer_power follow_gap_fix start_lanes
abort_feasible brake_with_lead attack_commits_enabled script_attack_without_gap_for_tests
tow_close brake_scale_for_tests late_brake_mode hot_wide pl_by_grip""".split())
D_FIELDS = {
    "RaceSession": {"results", "decision_prev", "passes", "pass_watch"},
    "World": {"input_buf", "last_vehicle_contact", "dive_limit_errors"},
    "Racecraft": {"counters", "trace"},
    "Driver": {"last_v_safe", "safe_hs", "safe_diag", "diag_side", "diag_yield", "diag_gate",
               "last_af_cap", "last_bwl", "last_v_hard", "last_law", "last_p_debug", "last_limiter"},
}
SCRATCH = {
    "neighbour_scratch": "step_sim_tick_overrides_observed で clear して全車の真値を格納",
    "laps_scratch": "step_sim_tick_overrides_observed で clear、全車の確定周回を extend",
    "override_scratch": "step_sim_tick_with_commands / manual_observed が当該呼出しの入力で再構築",
}

def classify(file, name, field, typ):
    if name == "World" and field == "racecraft_parts":
        return "B", "???????RaceSession ???? set_racecraft_parts ???????"
    if name == "World" and field in SCRATCH:
        return "C", SCRATCH[field]
    if ((name, field) in {("World", "step_pool"), ("LateralGains", "rows")}
            or name in {"StepPool", "Shared"}):
        return "E", "実行ワーカーまたは遅延生成キャッシュ。保存構築時に再作成"
    if re.search(r"Arc\s*<|\*(?:const|mut)\s|&\s*['A-Za-z[]|\bfn\s*\(", typ):
        other = "観測記録" if field in D_FIELDS.get(name, ()) else "参照先が可変か確認"
        return "F", f"{other}。ポインタを保存せず、識別子または参照先の値を復元"
    if name in A_TYPES or field in {
        "RaceSession": A_SESSION, "World": A_WORLD, "Driver": A_DRIVER,
        "Vehicle": {"params", "derived"}, "SnapshotBuffer": {"delay", "capacity"},
        "CheckerResults": {"distance", "mandatory"}
    }.get(name, ()):
        return "A", "構築入力または派生設定の候補。復元時の再構築条件に含める"
    if (name in {"PassEvent", "PassWatch", "CheckerFinish", "RacecraftCounters", "RacecraftTrace"}
            or (name == "Pair" and file.name == "pass_watch.rs")
            or field in D_FIELDS.get(name, ())):
        return "D", "観測値または記録。復元直後も読み出せるよう保持"
    if name == "World" and field == "contact_consequence":
        return "C", "Option の有無は A。作業配列は step_physics_observed で再初期化"
    return "B", "継続用として保守的に保持。型・変種の意味は定義行を参照"

def resolve(owner, typ):
    crate, file, *_ = owner
    for token in set(WORD.findall(typ)) & defs.keys():
        qualified = re.findall(r"((?:\w+::)+)" + token + r"\b", typ)
        choices = defs[token]
        if qualified:
            narrowed = []
            for path in qualified:
                modules = path.rstrip(":").split("::")
                first, last = modules[0], modules[-1]
                for d in choices:
                    if first.startswith("sim_") and d[0] != first.replace("_", "-"):
                        continue
                    if first in {"crate", "self", "super"} and d[0] != crate:
                        continue
                    if len(modules) > 1 and last not in d[1].parts and last != d[1].stem:
                        continue
                    narrowed.append(d)
            if narrowed:
                yield from narrowed
                continue
        local = [d for d in choices if d[1] == file]
        same_crate = [d for d in choices if d[0] == crate]
        yield from local or same_crate or choices

def traits(d):
    crate, file, name, _, _, derived = d
    return [trait in derived or any(re.search(r"\bimpl\s+(?:[\w:]+::)?" + trait + r"\s+for\s+" + name + r"\b", source)
                                    for (c, _), source in sources.items() if c == crate)
            for trait in ("Clone", "Debug", "PartialEq")]

queue = deque(d for name in ["RaceSession", "Pb2Config", "StepPool"] for d in defs[name])
seen = set()
rows = []
counts = Counter()
while queue:
    d = queue.popleft()
    if d in seen:
        continue
    seen.add(d)
    crate, path, name, line, body, _ = d
    implemented = traits(d)
    counts[crate, "types"] += 1
    counts[crate, "no_clone"] += not implemented[0]
    for field, typ, doc in body:
        tag, reason = classify(path, name, field, typ)
        rows.append((crate, path.as_posix(), line, name, field, typ, *implemented, tag, reason, doc))
        queue.extend(resolve(d, typ))

rows.extend([
    ("sim-core", "crates/sim-core/src/world.rs", 54, "handling_of", "MAPS",
     "Mutex<Vec<(String, Arc<HandlingMap>)>>", "", "", "", "E", "車両諸元の JSON をキーに同一の決定的な計算結果を再利用", ""),
    ("sim-core", "crates/sim-core/src/prof.rs", 55, "prof", "ACC",
     "RefCell<[(u128, u64); SLOTS]>", "", "", "", "E", "sim-profile の時間と回数の集計", ""),
    ("sim-driver", "crates/sim-driver/src/lateral_control.rs", 633, "LateralGains", "CACHE",
     "OnceLock<Mutex<HashMap<[u64; 14], Arc<LateralGains>>>>", "", "", "", "E", "入力のビット列から生成する遅延ゲイン表を共有", ""),
])
OUT.mkdir(parents=True, exist_ok=True)
with (OUT / "state-fields.csv").open("w", encoding="utf-8-sig", newline="") as output:
    writer = csv.writer(output)
    writer.writerow(("crate", "file", "definition_line", "type", "field_or_variant", "rust_type",
                     "clone", "debug", "partial_eq", "class", "reason", "source_doc"))
    writer.writerows(sorted(rows, key=lambda r: (r[0], r[1], r[2], r[3])))
print("crate,types,no_clone")
for crate in CRATES:
    print(crate, counts[crate, "types"], counts[crate, "no_clone"], sep=",")
print("total",len(seen),sum(counts[c,"no_clone"] for c in CRATES),sep=",")
print(dict(sorted(Counter(row[9] for row in rows).items())))
