// main.js — Engineering View のエントリポイント。
//
// これはデバッグ用計測器であり、製品レンダラではない（DECISIONS.md ADR-0003）。
// 影・反射・ポストエフェクト・スカイボックス・マテリアルの作り込みは行わない。
// 追加してよいのは検証とデバッグに直接寄与するものだけ。

import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import init, { WasmTrack, WasmWorld, WasmRace } from '../pkg/sim_wasm.js';
import { TimingTower, Timeline, buildPitLane, readStatuses, RUN, TOWER_CSS } from './race_view.js';
import { RaceReplay } from './race_replay.js';
import {
  STEP_M,
  sampleTrack,
  buildSurface,
  recolorSurface,
  buildLoop,
  buildSectorMarkers,
  buildStartFinish,
  buildBankingHighlight,
  buildDistanceMarkers,
  stationIndexAt,
  legendColorAt,
} from './track_mesh.js';
import {
  loadVehicleSpecText,
  buildVehicle,
  applyBodyPose,
  applyWheelPoses,
} from './vehicle_mesh.js';
import { Overlay, COLOR_MODES, LAYERS } from './overlay.js';

// module URL 基準で解決する。index.html の置き場所に依存しないため。
const TRACK_URL = new URL('../../assets/tracks/aoyama_ring.track.json', import.meta.url);
const VEHICLE_URL = new URL('../../assets/vehicles/gt_proto_a.spec.json', import.meta.url);
const PIT_URL = new URL('../../assets/tracks/aoyama_ring.pit.json', import.meta.url);

// Phase 6D（docs/phase-6d-viewer-wiring.md §5）: 既定はレース（ピット・戦略・DNF あり）。
// `?world=free` で従来の自由走行。`?seed=0x...`、`?arm=all|odd|even|none`。
const PARAMS = new URLSearchParams(window.location.search);
const RACE_MODE = PARAMS.get('world') !== 'free';
// PB2 のレースの設定（sim_session::Pb2Config）: `?preset=pb2` で PB2 現行（AO1+AA2+MM1+MJ1 オン）、
// 既定は全部オフ。`?race=n`（1..12）で 6C の受け入れレース n の種と車種構成（n >= 7 は混成）。
// `?field=mixed` で混成フィールド。
const RACE_PRESET = PARAMS.get('preset') === 'pb2' ? 'pb2' : 'default';
const RACE_N = (() => {
  const n = Number(PARAMS.get('race'));
  return Number.isInteger(n) && n >= 1 && n <= 12 ? n : null;
})();
const RACE_SEED =
  RACE_N !== null ? 0x6c0a0080n + BigInt(RACE_N) : BigInt(PARAMS.get('seed') ?? '0x6C0A0051');
const RACE_MIXED = RACE_N !== null ? RACE_N >= 7 : PARAMS.get('field') === 'mixed';
const RACE_PRESET_CODE = RACE_PRESET === 'pb2' ? 1 : 0;
const RACE_ARM = { none: 0, all: 1, odd: 2, even: 3 }[PARAMS.get('arm') ?? 'all'] ?? 1;
// 確認用: `?retire=5@600,12@1500` で車 5 をレース時刻 600 s（グリーンからではなく計算の先頭から）に
// レースコントロールがリタイアさせる（DNF 表示を見るため。RaceSession::schedule_retire）。
// [車番号（0 始まりの index）, sim tick] の並び。
const RACE_RETIRE = (PARAMS.get('retire') ?? '')
  .split(',')
  .map((x) => x.split('@').map(Number))
  .filter(([car, sec]) => Number.isInteger(car) && car >= 0 && Number.isFinite(sec) && sec >= 0)
  .map(([car, sec]) => [car, Math.round(sec * 60)]);
// Phase 6D-3: 計算のスレッド数（`?threads=1` で 1 スレッド）。既定はコア数 - 1（最大 16）。
// この PC（16 スレッド）で 25 分地点まで: 15 スレッド 82 s、8 スレッド 99 s。
const RACE_THREADS = Number(
  PARAMS.get('threads') ?? Math.max(1, Math.min(16, (navigator.hardwareConcurrency || 2) - 1))
);
// 再生速度（+ / - キー）。1 フレームの sim tick 上限もこの倍率で増やす。
const TIME_SCALES = [1, 2, 4, 8, 16, 32, 64];
// ピットのボックス付近（aoyama_ring.pit.json の box_first_s 3820 から中ほど）。
const PIT_VIEW_S = 3950;

// sim_vehicle::PHYSICS_DT と一致させること（240 Hz 固定）。WASM からは取れないので
// ここに定数として置く。ずれると駆動ループの実時間換算が狂う。
const PHYSICS_DT = 1 / 240;
// 1 フレームで消化してよい物理 tick の上限。WASM 側の MAX_STEPS_PER_CALL と一致させる。
const MAX_STEPS_PER_FRAME = 32;
// 1 台ぶんの入力ストライド [steer, throttle, brake, clutch, gear, drs]。
const INPUT_STRIDE = 6;
// sim_driver::SIM_DT（60 Hz 固定）。Simulation Tick の実時間。
const SIM_DT = 1 / 60;
// 1 フレームで消化してよい Simulation Tick の上限。WASM 側 MAX_SIM_STEPS_PER_CALL と一致。
const MAX_SIM_STEPS_PER_FRAME = 8;
// WasmWorld::driver_telemetry の 1 台あたり要素数。
const DRIVER_TELEMETRY_STRIDE = 12;
// DriverMode 判別子 -> ラベル（WASM は `as u8` で数値を返す。§Decision の宣言順）。
const DRIVER_MODES = [
  'FreeAir', 'Following', 'Attacking', 'Defending', 'SideBySide', 'Avoiding',
  'Recovering', 'PitIn', 'PitOut', 'UnderYellow', 'SafetyCar', 'BlueFlag',
];
// レーシングラインのサンプル間隔 [m]（RacingLine::DEFAULT_STEP_M と揃える）。
const RACING_LINE_STEP_M = 2.0;
// レーシングラインを路面から持ち上げる量 [m]（z-fight 回避）。
const RACING_LINE_LIFT_M = 0.06;
// バランス型ドライバーの能力値 14 個（DriverModel 宣言順）。
const BALANCED_ABILITIES = new Float64Array([
  0.6, 0.6, 0.6, 0.5, 0.5, 1.0, 0.5, 0.5, 0.5, 0.5, 0.5, 0.2, 1.0, 0.0,
]);

// ---- TASK-3-10: 24 台グリッド + 簡易 Broadcast Camera ----
//
// これは検証用の最小構成である。ここで組む能力値・グリッド幾何は
// sim-race::build_grid の厳密な検証済み実装（crates/sim-core/tests/grid_spawn.rs）を
// ビット精度で再現するものではない。24 台を無理なく走らせて観戦できれば十分
// （ADR-0003「デバッグ計測器であり製品レンダラではない」）。
const NUM_CARS = 24;
// pace, braking_skill, cornering_skill, racecraft, aggression, consistency,
// overtaking_skill, defending_skill, wet_skill, tyre_management, risk_tolerance,
// reaction_time, spatial_awareness, error_rate（DriverModel 宣言順）。
// 「本物のレースをしているように見える」ため、能力値に小さな分散を持たせる
// （TODO.md TASK-3-10 の指示どおり、過剰なランダム化はしない）。
const ABILITY_VARIANTS = [
  new Float64Array([0.65, 0.65, 0.65, 0.55, 0.6, 1.0, 0.6, 0.55, 0.5, 0.5, 0.55, 0.18, 1.0, 0.0]),
  new Float64Array([0.55, 0.6, 0.55, 0.5, 0.45, 1.0, 0.45, 0.5, 0.5, 0.5, 0.4, 0.22, 1.0, 0.0]),
  new Float64Array([0.6, 0.5, 0.6, 0.55, 0.55, 1.0, 0.55, 0.6, 0.5, 0.5, 0.5, 0.2, 1.0, 0.0]),
  new Float64Array([0.5, 0.55, 0.5, 0.45, 0.4, 1.0, 0.4, 0.45, 0.5, 0.5, 0.35, 0.25, 1.0, 0.0]),
  new Float64Array([0.62, 0.58, 0.58, 0.5, 0.65, 1.0, 0.65, 0.5, 0.5, 0.5, 0.6, 0.19, 1.0, 0.0]),
  new Float64Array([0.58, 0.62, 0.62, 0.5, 0.5, 1.0, 0.5, 0.55, 0.5, 0.5, 0.45, 0.21, 1.0, 0.0]),
];
// sim-race::grid::ROW_SPACING_FACTOR / crates/sim-core/tests/grid_spawn.rs::D_LAT_M を
// 参考にした簡易版（本物の build_grid の再実装ではない）。
const ROW_SPACING_FACTOR = 2.0;
const D_LAT_M = 2.117;

/**
 * `start_finish_s` の後方に 2 列千鳥でグリッドを組む（JS のみ・簡易版）。
 * `sim_race::build_grid` の幾何一致は狙わない（TODO.md TASK-3-10 の指示どおり）。
 */
function computeGridSlots(track, carLength, n) {
  const length = track.length();
  const sf = track.start_finish_s();
  const rowSpacing = ROW_SPACING_FACTOR * carLength;
  const headGap = rowSpacing;
  const slots = [];
  for (let i = 0; i < n; i += 1) {
    const col = i % 2; // 0 = 左, 1 = 右
    const row = Math.floor(i / 2);
    const t = col === 0 ? D_LAT_M / 2 : -D_LAT_M / 2;
    const stagger = col === 1 ? rowSpacing / 2 : 0;
    const s = (((sf - headGap - row * rowSpacing - stagger) % length) + length) % length;
    slots.push({ s, t });
  }
  return slots;
}

const overlay = new Overlay(document.getElementById('overlay'));

main().catch((err) => {
  console.error(err);
  overlay.setError(`起動に失敗: ${err.message ?? err}`);
});

async function main() {
  await init();

  const response = await fetch(TRACK_URL);
  if (!response.ok) {
    throw new Error(
      `${TRACK_URL} を取得できない (${response.status})。リポジトリルートから静的サーバを起動しているか確認する`
    );
  }
  const json = await response.text();

  const t0 = performance.now();
  const track = new WasmTrack(json);
  const tBuild = performance.now() - t0;

  const t1 = performance.now();
  const data = sampleTrack(track, STEP_M);
  const tSample = performance.now() - t1;
  console.info(
    `WasmTrack build ${tBuild.toFixed(1)} ms / sampling ${tSample.toFixed(1)} ms ` +
      `(${data.stationCount} stations @ ${data.step.toFixed(4)} m)`
  );

  const { scene, camera, renderer, controls } = createScene(data);
  const objects = buildObjects(scene, data);
  const probe = createProbe(scene);

  // ---- 車両（sim-core の World を WASM 越しに走らせる）----
  const specText = await loadVehicleSpecText(VEHICLE_URL);
  const spec = JSON.parse(specText);
  let world;
  const raceInputs = {};
  if (RACE_MODE) {
    // 受け入れ済みのレース組み立て（sim-session の RaceSession）。グリッド・能力値・ピット・戦略は
    // すべて Rust 側。計算は Web Worker が最大速度で先行し（race_worker.js）、ここは記録を
    // 再生して描くだけ（race_replay.js。WasmRace と同じ読み出しメソッドを持つ）。
    const pitResponse = await fetch(PIT_URL);
    if (!pitResponse.ok) throw new Error(`${PIT_URL} を取得できない (${pitResponse.status})`);
    raceInputs.pitText = await pitResponse.text();
    world = await RaceReplay.start({
      trackJson: json,
      specText,
      pitText: raceInputs.pitText,
      seed: RACE_SEED,
      arm: RACE_ARM,
      retire: RACE_RETIRE,
      lineStep: RACING_LINE_STEP_M,
      threads: RACE_THREADS,
      preset: RACE_PRESET_CODE,
      mixed: RACE_MIXED,
    });
  } else {
    world = new WasmWorld(json, specText);
    // Driver AI 車。走行計画を取り付けてから spawn_driver する（TASK-2-3）。
    // set_race_seed は u64 = wasm-bindgen では BigInt。
    world.set_race_seed(1n);
    world.attach_racing_line(RACING_LINE_STEP_M);
    // TASK-3-10: 24 台グリッド。start_finish_s の後方に 2 列千鳥で並べる（簡易版）。
    const gridSlots = computeGridSlots(track, spec.dimensions.length, NUM_CARS);
    for (let i = 0; i < gridSlots.length; i += 1) {
      const abilities = ABILITY_VARIANTS[i % ABILITY_VARIANTS.length];
      world.spawn_driver(gridSlots[i].s, gridSlots[i].t, abilities);
    }
  }
  const hasAi = world.vehicle_count() > 0;
  const carCount = world.vehicle_count();

  // N 台ぶんの車両メッシュ。各車体色をわずかに変えて見分けを付ける
  // （装飾ではなく、24 台の中から個々を識別するための検証用の手当て）。
  const cars = [];
  const carColors = [];
  for (let i = 0; i < carCount; i += 1) {
    const c = buildVehicle(spec);
    if (c.body?.material?.color) {
      c.body.material.color.setHSL((i / carCount) % 1, 0.55, 0.42);
    }
    carColors.push(`hsl(${Math.round(((i / carCount) % 1) * 360)},55%,50%)`);
    scene.add(c.group);
    cars.push(c);
  }

  // ---- Phase 6D: タイミングタワー・ピットレーン・退場車 ----
  let tower = null;
  let timeline = null;
  let statusStride = 0;
  let pitWindow = [0, 0];
  const retiredShown = new Array(carCount).fill(false);
  if (RACE_MODE) {
    const style = document.createElement('style');
    style.textContent = TOWER_CSS;
    document.head.appendChild(style);
    statusStride = world.car_status_stride();
    pitWindow = Array.from(world.pit_window_s());
    const pitLane = buildPitLane(
      Array.from(world.pit_lane_strip(2.0)),
      Array.from(world.pit_boxes())
    );
    scene.add(pitLane);
    objects.byId.pitlane = pitLane;
    tower = new TimingTower(document.getElementById('overlay'), carColors, (i) => selectCar(i));
    timeline = new Timeline(document.getElementById('overlay'), world, {
      setup: { preset: RACE_PRESET, race: RACE_N },
      // 抜きへ移動したら、抜いた車をチェイスカメラで追う。
      onPass: (p) => {
        selectCar(p.car);
        setCameraMode('chase');
      },
    });
  }
  let timeScaleIndex = 0;

  /// タワーと退場車の見た目を、いまの car_status から更新する（読み出しのみ）。
  function updateRaceView() {
    if (!RACE_MODE) return null;
    const statuses = readStatuses(world, statusStride);
    for (let i = 0; i < cars.length; i += 1) {
      const st = statuses[i];
      // Withdrawn は表示しない（World::withdraw の契約）。Retired はその場に暗い色で残す。
      cars[i].group.visible = st.runState !== RUN.WITHDRAWN;
      const retired = st.runState !== RUN.RUNNING;
      if (retired !== retiredShown[i] && cars[i].body?.material?.color) {
        cars[i].body.material.color.setHSL(
          (i / carCount) % 1,
          retired ? 0.05 : 0.55,
          retired ? 0.18 : 0.42
        );
        retiredShown[i] = retired;
      }
    }
    const order = Array.from(world.classification());
    tower.update(
      {
        simTick: Number(world.sim_tick()),
        greenTick: Number(world.green_tick()),
        windowOpenS: pitWindow[0],
        windowCloseS: pitWindow[1],
        timeScale: TIME_SCALES[timeScaleIndex],
      },
      statuses,
      order,
      selectedCarIndex
    );
    timeline.update();
    return { statuses, order };
  }
  const car = cars[0]; // 既存の単体車 API との互換用エイリアス。
  let selectedCarIndex = 0; // チェイスカメラ・テレメトリ・aim マーカーが追う対象。

  // レーシングライン（v_target で頂点着色）と AI 目標マーカー。
  const racingLineMesh = buildRacingLineMesh(world);
  if (racingLineMesh) {
    scene.add(racingLineMesh);
    objects.byId.racingline = racingLineMesh;
  }
  const aimGroup = buildAimMarkers();
  aimGroup.visible = hasAi;
  scene.add(aimGroup);
  objects.byId.aim = aimGroup;

  // AI 不在時のみ使う暫定スクリプト入力（既存経路。**Driver AI ではない**）。
  const input = { steer: 0.0, throttle: 0.35, brake: 0.0, gear: 1 };
  let autoShift = true;
  let simAccumulator = 0;
  let simLastTime = performance.now();

  function currentInputsFlat() {
    return new Float64Array([
      input.steer,
      input.throttle,
      input.brake,
      0.0, // clutch
      input.gear,
      0.0, // drs
    ]);
  }

  const EMPTY_MANUAL = new Float64Array(0);

  function driveWorld(nowMs) {
    const dtReal = Math.min((nowMs - simLastTime) / 1000, 0.25);
    simLastTime = nowMs;
    simAccumulator += dtReal;

    if (hasAi) {
      // Simulation Tick で進める（Driver フェーズ 1 回 + 物理 4 tick / sim tick）。
      const scale = TIME_SCALES[timeScaleIndex];
      let n = Math.floor((simAccumulator * scale) / SIM_DT);
      if (n <= 0) return;
      const cap = MAX_SIM_STEPS_PER_FRAME * scale;
      if (n > cap) n = cap;
      // 追いつけない分は捨てる（遅い端末で溜め込んで固まらないように）。
      simAccumulator = Math.max(0, simAccumulator - (n * SIM_DT) / scale);
      if (simAccumulator > 0.1) simAccumulator = 0;
      world.step_sim(n, EMPTY_MANUAL);
    } else {
      // 既存の手動経路（AI 0 台のとき）。
      let n = Math.floor(simAccumulator / PHYSICS_DT);
      if (n <= 0) return;
      if (n > MAX_STEPS_PER_FRAME) n = MAX_STEPS_PER_FRAME;
      simAccumulator -= n * PHYSICS_DT;
      if (autoShift) {
        const rpm = world.telemetry()[4];
        if (rpm > 6600 && input.gear < spec.drivetrain.gear_ratios.length) input.gear += 1;
        else if (rpm < 2600 && input.gear > 1) input.gear -= 1;
      }
      world.step(n, currentInputsFlat());
    }

    const bodyPoses = world.body_poses();
    const wheelPoses = world.wheel_poses();
    for (let i = 0; i < cars.length; i += 1) {
      applyBodyPose(cars[i].chassis, bodyPoses, i);
      applyWheelPoses(cars[i].wheels, wheelPoses, i);
    }
    overlay.setTelemetry(readTelemetry(world, data, selectedCarIndex));
    if (hasAi) {
      const d = readDriver(world, selectedCarIndex);
      overlay.setDriver(d);
      updateAimMarkers(aimGroup, d);
    }
    if (cameraMode === 'chase') updateChaseCamera(selectedCarIndex);
    else if (cameraMode === 'trackside') updateTracksideCamera();
    updateRaceView();
  }

  /// v_target を [min,max] で正規化して寒色→暖色に着色した折れ線を作る。
  function buildRacingLineMesh(w) {
    const flat = Array.from(w.sample_racing_line(RACING_LINE_STEP_M));
    const vtar = Array.from(w.sample_target_speed(RACING_LINE_STEP_M));
    if (flat.length < 6 || vtar.length < 2) return null;
    const n = flat.length / 3;
    let vmin = Infinity;
    let vmax = -Infinity;
    for (const v of vtar) {
      if (v < vmin) vmin = v;
      if (v > vmax) vmax = v;
    }
    const span = Math.max(vmax - vmin, 1e-6);
    const positions = new Float32Array(flat.length);
    const colors = new Float32Array(flat.length);
    for (let i = 0; i < n; i += 1) {
      positions[i * 3] = flat[i * 3];
      positions[i * 3 + 1] = flat[i * 3 + 1] + RACING_LINE_LIFT_M;
      positions[i * 3 + 2] = flat[i * 3 + 2];
      const u = (vtar[Math.min(i, vtar.length - 1)] - vmin) / span; // 0 遅い .. 1 速い
      // 寒色(青)→暖色(赤)。表示された色 = 値。
      colors[i * 3] = u;
      colors[i * 3 + 1] = 0.15 + 0.5 * (1 - Math.abs(u * 2 - 1));
      colors[i * 3 + 2] = 1 - u;
    }
    const geom = new THREE.BufferGeometry();
    geom.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    geom.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    const line = new THREE.LineLoop(
      geom,
      new THREE.LineBasicMaterial({ vertexColors: true })
    );
    line.name = 'racingline';
    line.userData.vRange = [vmin, vmax];
    return line;
  }

  function buildAimMarkers() {
    const g = new THREE.Group();
    g.name = 'aim';
    const aim = new THREE.Mesh(
      new THREE.SphereGeometry(0.8, 12, 8),
      new THREE.MeshBasicMaterial({ color: 0xffee44 })
    );
    aim.name = 'aim-point';
    const tgt = new THREE.Mesh(
      new THREE.SphereGeometry(0.6, 12, 8),
      new THREE.MeshBasicMaterial({ color: 0x44ffee })
    );
    tgt.name = 't-target';
    g.add(aim, tgt);
    return g;
  }

  function updateAimMarkers(group, driver) {
    if (!driver) return;
    const aim = group.getObjectByName('aim-point');
    const tgt = group.getObjectByName('t-target');
    // aim 点: aim_s のレーシングライン上の点。
    const aimWorld = lineWorldAt(racingLineMesh, driver.aimS, data.length);
    if (aimWorld && aim) aim.position.copy(aimWorld);
    // t_target 点: 現在 s の位置でトラック横方向へ t_target（+ が左）。
    const i = stationIndexAt(data, driver.s);
    const c = new THREE.Vector3(
      data.center[i * 3],
      data.center[i * 3 + 1],
      data.center[i * 3 + 2]
    );
    const left = new THREE.Vector3(
      data.left[i * 3] - c.x,
      data.left[i * 3 + 1] - c.y,
      data.left[i * 3 + 2] - c.z
    );
    if (left.lengthSq() > 1e-9) left.normalize();
    if (tgt) {
      tgt.position
        .copy(c)
        .addScaledVector(left, driver.tTarget)
        .setY(c.y + RACING_LINE_LIFT_M);
    }
  }

  /// 折れ線上の弧長 s に対応するワールド点（等間隔サンプルの線形補間）。
  function lineWorldAt(mesh, s, length) {
    if (!mesh) return null;
    const pos = mesh.geometry.getAttribute('position');
    const n = pos.count;
    const x = (((s % length) + length) % length) / length * n;
    const i0 = Math.floor(x) % n;
    const i1 = (i0 + 1) % n;
    const f = x - Math.floor(x);
    return new THREE.Vector3(
      pos.getX(i0) + (pos.getX(i1) - pos.getX(i0)) * f,
      pos.getY(i0) + (pos.getY(i1) - pos.getY(i0)) * f,
      pos.getZ(i0) + (pos.getZ(i1) - pos.getZ(i0)) * f
    );
  }

  // ---- チェイスカメラ（車体後方から。OrbitControls と排他）----
  // `cameraMode` は 'orbit' | 'chase' | 'trackside' の3値。既定は既存互換の 'orbit'。
  let cameraMode = 'orbit';
  function updateChaseCamera(i = selectedCarIndex) {
    const p = world.body_poses();
    const b = i * 7;
    if (b + 6 >= p.length) return;
    const pos = new THREE.Vector3(p[b], p[b + 1], p[b + 2]);
    const q = new THREE.Quaternion(p[b + 3], p[b + 4], p[b + 5], p[b + 6]);
    const back = new THREE.Vector3(-1, 0, 0).applyQuaternion(q); // 車体前方の逆
    const up = new THREE.Vector3(0, 1, 0);
    camera.position.copy(pos).addScaledVector(back, 12).addScaledVector(up, 4.5);
    controls.target.copy(pos);
    controls.update();
  }

  // ---- トラックサイドカメラ（固定点から、通過する車を追う）----
  //
  // 固定点は S/F の反対側（トラック半周先）に置く。位置と向きはすべて
  // 既存のサンプル済みトラックデータ（data.center/left/right）と
  // World が既に公開しているテレメトリ（s, t）だけから作る。
  // sim-core / sim-race にカメラ用の API を足してはいない（CLAUDE.md 原則 4）。
  const TRACKSIDE_S = (data.startFinishS + data.length * 0.5) % data.length;
  const TRACKSIDE_STATION = stationIndexAt(data, TRACKSIDE_S);
  const tracksideFixed = (() => {
    const i = TRACKSIDE_STATION;
    const c = new THREE.Vector3(data.center[i * 3], data.center[i * 3 + 1], data.center[i * 3 + 2]);
    const r = new THREE.Vector3(data.right[i * 3], data.right[i * 3 + 1], data.right[i * 3 + 2]);
    const outward = r.clone().sub(c);
    if (outward.lengthSq() > 1e-9) outward.normalize();
    else outward.set(1, 0, 0);
    const pos = r.clone().addScaledVector(outward, 10).add(new THREE.Vector3(0, 4, 0));
    return { pos, center: c };
  })();

  /// 現在 `TRACKSIDE_S` に最も近い車の添字。`world.telemetry()` の s だけを使う
  /// （トラック座標の唯一の正は Simulation Core。ここで再計算しない）。
  function nearestCarToTrackside() {
    const tele = world.telemetry();
    const n = tele.length / 25;
    let best = -1;
    let bestDist = Infinity;
    for (let i = 0; i < n; i += 1) {
      const s = tele[i * 25];
      let d = Math.abs(s - TRACKSIDE_S);
      d = Math.min(d, data.length - d); // 周回境界をまたぐ距離
      if (d < bestDist) {
        bestDist = d;
        best = i;
      }
    }
    return best;
  }

  function updateTracksideCamera() {
    camera.position.copy(tracksideFixed.pos);
    const nearest = nearestCarToTrackside();
    let target = tracksideFixed.center;
    if (nearest >= 0) {
      const p = world.body_poses();
      const b = nearest * 7;
      if (b + 2 < p.length) target = new THREE.Vector3(p[b], p[b + 1], p[b + 2]);
    }
    camera.up.set(0, 1, 0);
    camera.lookAt(target);
    controls.target.copy(target);
  }

  let mode = 'curvature';
  const visibility = {};
  LAYERS.forEach((l) => {
    visibility[l.id] = true;
  });

  overlay.setTrackInfo(data);
  overlay.setModes(mode);
  overlay.setLayers(visibility);
  applyLegend(objects.legend, mode);

  function applyLegend(legend, activeMode) {
    overlay.setLegend(legend, activeMode);
    overlay.paintLegendBar((u) => legendColorAt(legend, u));
  }

  function setMode(id) {
    if (!COLOR_MODES.some((m) => m.id === id)) return;
    mode = id;
    const legend = recolorSurface(objects.surface, data, mode);
    overlay.setModes(mode);
    applyLegend(legend, mode);
  }

  function setLayerVisible(id, on) {
    if (!(id in objects.byId)) return;
    visibility[id] = on;
    objects.byId[id].visible = on;
    overlay.setLayers(visibility);
  }

  // ---- カメラモード切り替え（TASK-3-10）----
  // orbit（既存の自由視点）/ chase（車体追従）/ trackside（固定点から通過を追う）。
  const CAMERA_MODES = ['orbit', 'chase', 'trackside'];
  function setCameraMode(next) {
    if (!CAMERA_MODES.includes(next)) return;
    cameraMode = next;
    controls.enabled = cameraMode === 'orbit';
    if (cameraMode === 'chase') updateChaseCamera(selectedCarIndex);
    else if (cameraMode === 'trackside') updateTracksideCamera();
    overlay.setCamera?.(cameraMode, selectedCarIndex);
  }

  function selectCar(i) {
    if (carCount <= 0) return;
    selectedCarIndex = ((i % carCount) + carCount) % carCount;
    overlay.setCamera?.(cameraMode, selectedCarIndex);
  }

  overlay.setCamera?.(cameraMode, selectedCarIndex);

  // ---- WASD によるカメラ移動 ----
  // 物理キー位置（event.code）で判定するので、IME や配列に左右されない。
  // 速度は注視点までの距離に比例させ、全景でも車両付近でも同じ感覚で動かせるようにする。
  const WASD_CODES = new Set(['KeyW', 'KeyA', 'KeyS', 'KeyD']);
  const WASD_MIN_SPEED = 30; // [m/s]
  const WASD_SPEED_PER_DISTANCE = 0.6; // [1/s]
  const WASD_SHIFT_FACTOR = 3;
  const heldMoveKeys = new Set();
  // 次のフレームまでに離された短いタップも取りこぼさないよう、1 フレームぶん保持する。
  const tappedMoveKeys = new Set();
  let shiftHeld = false;
  let wasdLastTime = performance.now();
  const wasdForward = new THREE.Vector3();
  const wasdRight = new THREE.Vector3();
  const WORLD_UP = new THREE.Vector3(0, 1, 0);

  /// chase / trackside の見た目のまま orbit へ移る。注視点をカメラ前方に置き直すので視点は飛ばない。
  function detachToFreeCamera() {
    camera.getWorldDirection(wasdForward);
    camera.up.copy(WORLD_UP);
    controls.target.copy(camera.position).addScaledVector(wasdForward, 30);
    setCameraMode('orbit');
  }

  function updateWasdCamera(nowMs) {
    const dt = Math.min((nowMs - wasdLastTime) / 1000, 0.1);
    wasdLastTime = nowMs;
    const isDown = (code) => heldMoveKeys.has(code) || tappedMoveKeys.has(code);
    const moveZ = (isDown('KeyW') ? 1 : 0) - (isDown('KeyS') ? 1 : 0);
    const moveX = (isDown('KeyD') ? 1 : 0) - (isDown('KeyA') ? 1 : 0);
    tappedMoveKeys.clear();
    if (moveZ === 0 && moveX === 0) return;
    if (cameraMode !== 'orbit') detachToFreeCamera();

    // 高さを保ったまま水平面内を動く。真下を向いているときは画面の上方向を前とする。
    camera.getWorldDirection(wasdForward);
    wasdForward.y = 0;
    if (wasdForward.lengthSq() < 1e-6) wasdForward.set(0, 1, 0).applyQuaternion(camera.quaternion).setY(0);
    wasdForward.normalize();
    wasdRight.crossVectors(wasdForward, WORLD_UP).normalize();

    const distance = camera.position.distanceTo(controls.target);
    const speed =
      Math.max(WASD_MIN_SPEED, distance * WASD_SPEED_PER_DISTANCE) *
      (shiftHeld ? WASD_SHIFT_FACTOR : 1);
    const length = Math.hypot(moveX, moveZ);
    const step = (speed * dt) / length;
    camera.position.addScaledVector(wasdForward, moveZ * step).addScaledVector(wasdRight, moveX * step);
    controls.target.addScaledVector(wasdForward, moveZ * step).addScaledVector(wasdRight, moveX * step);
  }

  window.addEventListener('keyup', (event) => {
    heldMoveKeys.delete(event.code);
    shiftHeld = event.shiftKey;
  });
  // フォーカスが外れると keyup が届かず、押しっぱなしのまま流れ続けるのを防ぐ。
  window.addEventListener('blur', () => {
    heldMoveKeys.clear();
    tappedMoveKeys.clear();
    shiftHeld = false;
  });

  window.addEventListener('keydown', (event) => {
    shiftHeld = event.shiftKey;
    if (WASD_CODES.has(event.code)) {
      if (!event.ctrlKey && !event.metaKey && !event.altKey) {
        heldMoveKeys.add(event.code);
        tappedMoveKeys.add(event.code);
      }
      return;
    }
    const key = event.key.toLowerCase();
    if (key === '+' || key === '=') {
      timeScaleIndex = Math.min(TIME_SCALES.length - 1, timeScaleIndex + 1);
      return;
    }
    if (key === '-') {
      timeScaleIndex = Math.max(0, timeScaleIndex - 1);
      return;
    }
    if (key === ' ' && RACE_MODE) {
      timeline.act('pause');
      event.preventDefault();
      return;
    }
    if (key === 'p' && RACE_MODE) {
      setCameraMode('orbit');
      window.__engview.focusAt(PIT_VIEW_S, 90, 70);
      return;
    }
    if (key === 'c') {
      const idx = CAMERA_MODES.indexOf(cameraMode);
      setCameraMode(CAMERA_MODES[(idx + 1) % CAMERA_MODES.length]);
      return;
    }
    if (key === '[') {
      selectCar(selectedCarIndex - 1);
      return;
    }
    if (key === ']') {
      selectCar(selectedCarIndex + 1);
      return;
    }
    const modeEntry = COLOR_MODES.find((m) => m.key === key);
    if (modeEntry) {
      setMode(modeEntry.id);
      return;
    }
    const layer = LAYERS.find((l) => l.key === key);
    if (layer) {
      setLayerVisible(layer.id, !visibility[layer.id]);
    }
  });

  // ---- ホバーによる数値読み取り ----
  const raycaster = new THREE.Raycaster();
  const pointer = new THREE.Vector2();
  let pointerActive = false;

  renderer.domElement.addEventListener('pointermove', (event) => {
    const rect = renderer.domElement.getBoundingClientRect();
    pointer.x = ((event.clientX - rect.left) / rect.width) * 2 - 1;
    pointer.y = -((event.clientY - rect.top) / rect.height) * 2 + 1;
    pointerActive = true;
  });
  renderer.domElement.addEventListener('pointerleave', () => {
    pointerActive = false;
    probe.visible = false;
    overlay.setReadout(null);
  });

  function updateReadout() {
    if (!pointerActive || !objects.surface.visible) return;
    raycaster.setFromCamera(pointer, camera);
    const hits = raycaster.intersectObject(objects.surface, false);
    if (hits.length === 0) {
      probe.visible = false;
      overlay.setReadout(null);
      return;
    }
    const p = hits[0].point;
    // 幾何の解釈は必ず Simulation Core 側に問い合わせる。
    const st = track.world_to_track(p.x, p.y, p.z);
    const s = st[0];
    const i = stationIndexAt(data, s);
    probe.position.copy(p);
    probe.visible = true;
    overlay.setReadout({
      s,
      t: st[1],
      curvature: data.curvature[i],
      banking: data.banking[i],
      width: data.width[i],
      widthLeft: distance3(data.left, data.center, i),
      widthRight: distance3(data.right, data.center, i),
      elevation: p.y,
      sector: `S${sectorOf(data, s) + 1}`,
    });
  }

  window.addEventListener('resize', () => {
    camera.aspect = window.innerWidth / window.innerHeight;
    camera.updateProjectionMatrix();
    renderer.setSize(window.innerWidth, window.innerHeight);
  });

  renderer.setAnimationLoop(() => {
    driveWorld(performance.now());
    updateWasdCamera(performance.now());
    controls.update();
    updateReadout();
    renderer.render(scene, camera);
  });

  // 自動検証とスクリーンショット取得のためのハンドル。
  // 計測器を外から操作できないと、表示の正しさを機械的に確認できない。
  // 読み出し・視点操作・ControlInput の指定のみ。位置や速度を直接書く API は足さない
  // （実シミュレーションの唯一の駆動手段が ControlInput のため setInput は許容される）。
  window.__engview = {
    THREE,
    scene,
    camera,
    controls,
    data,
    track,
    objects,
    world,
    car,
    cars,
    carCount,
    // 検証用（読み出しのみ）: 初期化済みモジュールの WasmWorld と、起動時に読んだ
    // 定義 JSON。ネイティブ参照と突き合わせる別の World をブラウザ内で組める。
    WasmWorld,
    __trackJson: json,
    __specText: specText,
    setMode,
    setLayerVisible,
    setCameraMode,
    selectCar,
    get cameraMode() {
      return cameraMode;
    },
    get selectedCarIndex() {
      return selectedCarIndex;
    },
    // Phase 6D（読み出しと再生速度のみ）。
    raceMode: RACE_MODE,
    setTimeScale(x) {
      const k = TIME_SCALES.indexOf(x);
      if (k >= 0) timeScaleIndex = k;
      return TIME_SCALES[timeScaleIndex];
    },
    /// 見ている時刻を `tick` へ（RaceReplay.seek。計算には触れない）。
    seek: (tick) => world.seek(tick),
    timeline: () => timeline,
    raceStatus: () => updateRaceView(),
    /// 移動と通常再生のビット一致の確認（Phase 6D-2）: Worker（画面の再生と移動が見ている計算）が
    /// tick `t` に着いたときの state_digest と、メインスレッドの別の WasmRace を通常再生と同じ
    /// 1 フレーム 8 tick 以下の刻みで `t` まで進めた state_digest を返す。`t` は 6 の倍数で、
    /// Worker がまだ着いていない tick にする。
    async digestCheck(t) {
      const fromWorker = world.digestAt(t);
      const ref = WasmRace.with_preset(
        json,
        specText,
        raceInputs.pitText,
        RACE_SEED,
        RACE_ARM,
        RACE_PRESET_CODE,
        RACE_MIXED
      );
      for (const [car, tick] of RACE_RETIRE) ref.schedule_retire(car, tick);
      const pattern = [8, 3, 8, 1, 8, 5];
      let k = 0;
      while (ref.sim_tick() < t) {
        ref.step_sim(Math.min(pattern[k % pattern.length], t - ref.sim_tick()));
        k += 1;
        // 600 tick ごとに制御を返す（画面を止めない。結果には関係しない）。
        if (k % 100 === 0) {
          await new Promise((r) => {
            const ch = new MessageChannel();
            ch.port1.onmessage = () => r();
            ch.port2.postMessage(0);
          });
        }
      }
      const normal = ref.state_digest();
      ref.free();
      return { tick: t, worker: await fromWorker, normal };
    },
    /// `s` [m] の地点を、高さ `height` m から距離 `dist` m で見る。
    focusAt(s, dist = 60, height = 40) {
      const i = stationIndexAt(data, s);
      const p = new THREE.Vector3(
        data.center[i * 3],
        data.center[i * 3 + 1],
        data.center[i * 3 + 2]
      );
      controls.target.copy(p);
      camera.position.set(p.x, p.y + height, p.z + dist);
      camera.near = 0.5;
      camera.updateProjectionMatrix();
      controls.update();
      return { s: data.stationS[i], index: i };
    },
    /// 1 tick だけ進める（CDP 検証用）。AI 車なら 1 Simulation Tick、
    /// そうでなければ 1 物理 tick。描画も 1 回更新する。
    stepOnce() {
      if (hasAi) world.step_sim(1, EMPTY_MANUAL);
      else world.step(1, currentInputsFlat());
      const bodyPoses = world.body_poses();
      const wheelPoses = world.wheel_poses();
      for (let i = 0; i < cars.length; i += 1) {
        applyBodyPose(cars[i].chassis, bodyPoses, i);
        applyWheelPoses(cars[i].wheels, wheelPoses, i);
      }
      overlay.setTelemetry(readTelemetry(world, data, selectedCarIndex));
      if (hasAi) {
        const d = readDriver(world, selectedCarIndex);
        overlay.setDriver(d);
        updateAimMarkers(aimGroup, d);
      }
      return {
        telemetry: readTelemetry(world, data, selectedCarIndex),
        driver: readDriver(world, selectedCarIndex),
      };
    },
    /// 暫定スクリプト入力の上書き。指定したキーだけ更新する。
    setInput(partial = {}) {
      if ('steer' in partial) input.steer = partial.steer;
      if ('throttle' in partial) input.throttle = partial.throttle;
      if ('brake' in partial) input.brake = partial.brake;
      if ('gear' in partial) {
        input.gear = partial.gear;
        autoShift = false; // 明示指定されたら自動ギアを止める
      }
      if ('autoShift' in partial) autoShift = !!partial.autoShift;
      return { ...input, autoShift };
    },
    vehicle: {
      bodyPose: (i = 0) => Array.from(world.body_poses()).slice(i * 7, i * 7 + 7),
      wheelPoses: (i = 0) => Array.from(world.wheel_poses()).slice(i * 28, i * 28 + 28),
      telemetry: (i = 0) => readTelemetry(world, data, i),
    },
    // 検証用（読み出しのみ）。Driver AI と走行計画。
    hasAi,
    driverTelemetry: (i = 0) => readDriver(world, i),
    racingLine: () => ({
      points: Array.from(world.sample_racing_line(RACING_LINE_STEP_M)),
      targetSpeed: Array.from(world.sample_target_speed(RACING_LINE_STEP_M)),
      vRange: racingLineMesh ? racingLineMesh.userData.vRange : null,
    }),
    /// 車体後方からのチェイスカメラ（既存互換 API）。OrbitControls の手動操作とは排他。
    followCar(on = true) {
      setCameraMode(on ? 'chase' : 'orbit');
      return cameraMode === 'chase';
    },
  };
}

/// driver_telemetry() の平坦配列（1 台ぶん 12 要素）を読みやすい形に展開する。
/// has_driver = 0 なら null。
function readDriver(world, i) {
  const t = world.driver_telemetry();
  const b = i * DRIVER_TELEMETRY_STRIDE;
  if (t.length < b + DRIVER_TELEMETRY_STRIDE || t[b] !== 1) return null;
  const tele = world.telemetry();
  const speed = tele.length >= 25 ? tele[i * 25 + 3] : 0;
  return {
    id: i,
    tTarget: t[b + 1],
    vTarget: t[b + 2],
    lookahead: t[b + 3],
    aimS: t[b + 4],
    mode: DRIVER_MODES[t[b + 5]] ?? `#${t[b + 5]}`,
    confidence: t[b + 6],
    s: t[b + 7],
    t: t[b + 8],
    headingError: t[b + 9],
    sideslip: t[b + 10],
    gripUsageMax: t[b + 11],
    speed,
  };
}

/// telemetry() の平坦配列（1 台あたり 25 要素、TELEMETRY_STRIDE）から `i` 台目を
/// 読みやすい形に展開する。
const TELEMETRY_STRIDE = 25;
function readTelemetry(world, data, i = 0) {
  const flat = world.telemetry();
  const b0 = i * TELEMETRY_STRIDE;
  if (flat.length < b0 + TELEMETRY_STRIDE) return null;
  const t = flat.slice(b0, b0 + TELEMETRY_STRIDE);
  const wheelLabels = ['FL', 'FR', 'RL', 'RR'];
  const wheels = wheelLabels.map((label, k) => {
    const b = 9 + k * 4;
    return {
      label,
      load: t[b],
      slipRatio: t[b + 1],
      slipAngle: t[b + 2],
      gripUsage: t[b + 3],
    };
  });
  const standings = world.standings();
  return {
    id: i,
    s: t[0],
    t: t[1],
    laps: t[2],
    speedKmh: t[3] * 3.6,
    rpm: t[4],
    gear: t[5],
    inSteer: t[6],
    inThrottle: t[7],
    inBrake: t[8],
    sector: `S${sectorOf(data, t[0]) + 1}`,
    standing: `P${standings.indexOf(i) + 1}`,
    wheels,
  };
}

/// `Track::sector_of` と同じ規則（境界以上の個数）。
function sectorOf(data, s) {
  const wrapped = ((s % data.length) + data.length) % data.length;
  return data.sectorBoundaries.filter((b) => wrapped >= b).length;
}

function distance3(a, b, i) {
  return Math.hypot(a[i * 3] - b[i * 3], a[i * 3 + 1] - b[i * 3 + 1], a[i * 3 + 2] - b[i * 3 + 2]);
}

function createScene(data) {
  const scene = new THREE.Scene();
  scene.background = new THREE.Color(0x101216);

  const renderer = new THREE.WebGLRenderer({ antialias: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.setSize(window.innerWidth, window.innerHeight);
  document.getElementById('viewport').appendChild(renderer.domElement);

  // トラックの広がりからカメラ距離を決める。
  const box = new THREE.Box3();
  const v = new THREE.Vector3();
  for (let i = 0; i < data.surface.length; i += 3) {
    v.set(data.surface[i], data.surface[i + 1], data.surface[i + 2]);
    box.expandByPoint(v);
  }
  const center = box.getCenter(new THREE.Vector3());
  const size = box.getSize(new THREE.Vector3());
  const extent = Math.max(size.x, size.z);

  const camera = new THREE.PerspectiveCamera(
    50,
    window.innerWidth / window.innerHeight,
    1,
    extent * 20
  );
  camera.position.set(center.x, center.y + extent * 0.75, center.z + extent * 0.75);

  const controls = new OrbitControls(camera, renderer.domElement);
  controls.target.copy(center);
  controls.enableDamping = true;
  controls.dampingFactor = 0.12;
  controls.update();

  scene.userData.center = center;
  scene.userData.extent = extent;
  return { scene, camera, renderer, controls };
}

function buildObjects(scene, data) {
  const { mesh: surface, legend } = buildSurface(data, 'curvature');
  scene.add(surface);

  const centerline = buildLoop(data.center, 0xffffff, 0.05);
  centerline.name = 'centerline';
  scene.add(centerline);

  const edges = new THREE.Group();
  edges.name = 'edges';
  edges.add(buildLoop(data.left, 0x22ff88, 0.05));
  edges.add(buildLoop(data.right, 0xff8822, 0.05));
  scene.add(edges);

  const sectors = new THREE.Group();
  sectors.name = 'sectors';
  sectors.add(buildSectorMarkers(data));
  sectors.add(buildStartFinish(data));
  scene.add(sectors);

  const banking = buildBankingHighlight(data);
  banking.name = 'banking';
  scene.add(banking);

  const markers = buildDistanceMarkers(data);
  markers.name = 'markers';
  scene.add(markers);

  // y = 0 のグリッド。標高を目で読むための基準面。
  const extent = scene.userData.extent;
  const grid = new THREE.GridHelper(extent * 1.5, 30, 0x445566, 0x222a33);
  grid.position.set(scene.userData.center.x, 0, scene.userData.center.z);
  grid.name = 'grid';
  scene.add(grid);

  return {
    surface,
    legend,
    byId: { surface, centerline, edges, sectors, banking, markers, grid },
  };
}

/// ホバー位置を示す小さな球。装飾ではなく、読み取り位置の明示。
function createProbe(scene) {
  const probe = new THREE.Mesh(
    new THREE.SphereGeometry(1.2, 12, 8),
    new THREE.MeshBasicMaterial({ color: 0xffffff })
  );
  probe.visible = false;
  scene.add(probe);
  return probe;
}
