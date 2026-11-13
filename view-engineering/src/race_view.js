// race_view.js — Phase 6D: ピット・戦略・退場車の表示（docs/phase-6d-viewer-wiring.md §5）。
//
// 表示は読み出しだけ。WasmRace の car_status() / classification() を数値のまま並べる。
// シミュレーションへ書き戻す経路は持たない（原則 1, 4, 8）。

import * as THREE from 'three';

// car_status() の 1 台ぶんの並び（crates/sim-wasm WasmRace::car_status の doc と同じ順）。
export const STATUS_FIELDS = [
  'car', 'position', 'laps', 's', 't', 'speed', 'pitPhase', 'stops', 'compoundId',
  'stintLaps', 'fuelKg', 'tyreFrontC', 'tyreRearC', 'paceMode', 'runState', 'dnfReason',
  'gapToLeaderS', 'intervalS', 'lastLapS',
];

export const PIT_PHASE = { RACING: 0, BOXING: 1, IN_LANE: 2, STATIONARY: 3, RELEASED: 4 };
export const PACE = { NORMAL: 0, PUSH: 1, SAVE: 2, NONE: 3 };
export const RUN = { RUNNING: 0, RETIRED: 1, WITHDRAWN: 2 };
const DNF_REASON = ['', 'Beached', 'ピット手続き', 'その他'];
// sim-core consumables の COMPOUND_GT_SLICK_MEDIUM = 1。
const COMPOUND_LETTER = { 1: 'M' };

/** car_status() の平坦配列を 1 台ずつのオブジェクトにする。 */
export function readStatuses(race, stride) {
  const flat = race.car_status();
  const out = [];
  for (let b = 0; b + stride <= flat.length; b += stride) {
    const o = {};
    STATUS_FIELDS.forEach((name, k) => {
      o[name] = flat[b + k];
    });
    out.push(o);
  }
  return out;
}

function fmtClock(sec) {
  const s = Math.max(0, sec);
  const m = Math.floor(s / 60);
  const r = Math.floor(s % 60);
  return `${m}:${String(r).padStart(2, '0')}`;
}

function fmtGap(st, leader) {
  if (st.position === 1) return 'Leader';
  // ピット中は差の代わりに PIT（中継と同じ）。差は最後に線を越えた時点の値なので、
  // その後に順位が入れ替わると負になりうる。負は出さない。
  if (st.pitPhase === PIT_PHASE.IN_LANE || st.pitPhase === PIT_PHASE.STATIONARY) return 'PIT';
  const gap = st.gapToLeaderS;
  if (!Number.isFinite(gap) || gap < 0) return '—';
  const lap = leader && Number.isFinite(leader.lastLapS) ? leader.lastLapS : NaN;
  if (Number.isFinite(lap) && gap >= lap) return `+${Math.floor(gap / lap)} L`;
  return `+${gap.toFixed(1)}`;
}

function badge(st) {
  if (st.runState !== RUN.RUNNING) return ['DNF', 'b-dnf'];
  switch (st.pitPhase) {
    case PIT_PHASE.BOXING: return ['BOX', 'b-box'];
    case PIT_PHASE.IN_LANE: return ['PIT', 'b-pit'];
    case PIT_PHASE.STATIONARY: return ['STOP', 'b-stop'];
    case PIT_PHASE.RELEASED: return ['OUT', 'b-out'];
    default: return ['', ''];
  }
}

function pace(st) {
  if (st.runState !== RUN.RUNNING) return ['', ''];
  switch (st.paceMode) {
    case PACE.PUSH: return ['▲', 'p-push'];
    case PACE.SAVE: return ['▼', 'p-save'];
    case PACE.NORMAL: return ['–', 'p-norm'];
    default: return ['', ''];
  }
}

/** タイミングタワー（HTML）。行のクリックで車を選ぶ（onSelect）。 */
export class TimingTower {
  constructor(parent, carColors, onSelect) {
    this.root = document.createElement('div');
    this.root.id = 'tower';
    parent.appendChild(this.root);
    this.carColors = carColors;
    this.onSelect = onSelect;
    this.root.addEventListener('click', (ev) => {
      const tr = ev.target.closest('tr[data-car]');
      if (tr) this.onSelect(Number(tr.dataset.car));
    });
    this.lastHtml = '';
  }

  /**
   * @param {object} clock { simTick, greenTick, windowOpenS, windowCloseS, timeScale }
   * @param {object[]} statuses readStatuses の結果（car 順）
   * @param {number[]} order classification()（表示順の car）
   * @param {number} selected 選択中の car
   */
  update(clock, statuses, order, selected) {
    const leader = statuses[order[0]];
    let head;
    if (clock.greenTick < 0) {
      head = '<span class="t-head">GRID</span>';
    } else {
      const raceS = (clock.simTick - clock.greenTick) / 60;
      let win;
      if (raceS < clock.windowOpenS) win = `PIT WINDOW ${fmtClock(clock.windowOpenS)}`;
      else if (raceS <= clock.windowCloseS) win = '<span class="w-open">PIT WINDOW OPEN</span>';
      else win = 'PIT WINDOW CLOSED';
      head = `<span class="t-head">LAP ${(leader?.laps ?? 0) + 1}</span> ${fmtClock(raceS)} · ${win}`;
    }
    const rows = order.map((car) => {
      const st = statuses[car];
      const [btxt, bcls] = badge(st);
      const [ptxt, pcls] = pace(st);
      const out = st.runState !== RUN.RUNNING;
      const tyre = `${COMPOUND_LETTER[st.compoundId] ?? '?'} ${st.stintLaps}`;
      const gap = out ? (DNF_REASON[st.dnfReason] ?? '') : fmtGap(st, leader);
      const cls = [out ? 'out' : '', car === selected ? 'sel' : ''].join(' ');
      return (
        `<tr data-car="${car}" class="${cls}">` +
        `<td class="pos">${st.position}</td>` +
        `<td><span class="chip" style="background:${this.carColors[car]}"></span>${car + 1}</td>` +
        `<td class="gap">${gap}</td>` +
        `<td class="tyre">${tyre}</td>` +
        `<td class="stops">${st.stops}</td>` +
        `<td class="${pcls}">${ptxt}</td>` +
        `<td><span class="badge ${bcls}">${btxt}</span></td>` +
        '</tr>'
      );
    });
    const html =
      `<div class="t-top">${head} <span class="t-scale">×${clock.timeScale}</span></div>` +
      '<table><thead><tr><th>P</th><th>#</th><th>Gap</th><th>Tyre</th><th>Stp</th><th>Pace</th><th></th></tr></thead>' +
      `<tbody>${rows.join('')}</tbody></table>`;
    if (html !== this.lastHtml) {
      this.root.innerHTML = html;
      this.lastHtml = html;
    }
  }
}

/**
 * ピットレーンの路面帯とボックスの印。
 * strip: pit_lane_strip(step) の [x,y,z](inner), [x,y,z](outer) の繰り返し。
 * boxes: pit_boxes() の [x,y,z,heading] の繰り返し。
 */
export function buildPitLane(strip, boxes) {
  const group = new THREE.Group();
  group.name = 'pitlane';
  const lift = 0.03;
  const n = Math.floor(strip.length / 6);
  if (n >= 2) {
    const pos = new Float32Array(n * 2 * 3);
    for (let i = 0; i < n; i += 1) {
      for (let k = 0; k < 6; k += 1) pos[i * 6 + k] = strip[i * 6 + k];
      pos[i * 6 + 1] += lift;
      pos[i * 6 + 4] += lift;
    }
    const idx = [];
    for (let i = 0; i + 1 < n; i += 1) {
      const a = i * 2;
      idx.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    geo.setIndex(idx);
    const mesh = new THREE.Mesh(
      geo,
      new THREE.MeshBasicMaterial({ color: 0x3b4450, side: THREE.DoubleSide })
    );
    group.add(mesh);
    // 両端の線（帯の境界を読めるように）。
    for (const off of [0, 3]) {
      const line = [];
      for (let i = 0; i < n; i += 1) {
        line.push(pos[i * 6 + off], pos[i * 6 + off + 1] + 0.01, pos[i * 6 + off + 2]);
      }
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.BufferAttribute(new Float32Array(line), 3));
      group.add(new THREE.Line(g, new THREE.LineBasicMaterial({ color: 0xc8ccd2 })));
    }
  }
  // ボックス: 停止位置に 4 m × 2.5 m の白い枠。
  const boxGeo = new THREE.EdgesGeometry(new THREE.PlaneGeometry(4.0, 2.5));
  const boxMat = new THREE.LineBasicMaterial({ color: 0xffffff });
  for (let b = 0; b + 4 <= boxes.length; b += 4) {
    const frame = new THREE.LineSegments(boxGeo, boxMat);
    frame.rotation.x = -Math.PI / 2;
    const holder = new THREE.Group();
    holder.add(frame);
    holder.position.set(boxes[b], boxes[b + 1] + lift + 0.02, boxes[b + 2]);
    // heading は three.js の rotation.y の向き（WasmRace::pit_boxes、atan2(-tz, tx)）。
    holder.rotation.y = boxes[b + 3];
    group.add(holder);
  }
  return group;
}

/** タワーと配色のスタイル（数値を読むための最低限）。 */
export const TOWER_CSS = `
#tower { position:absolute; top:8px; right:296px; width:330px; padding:6px 8px;
  background:rgba(0,0,0,0.78); border:1px solid #333c46; pointer-events:auto; }
#tower .t-top { margin-bottom:4px; white-space:nowrap; }
#tower .t-head { font-weight:bold; }
#tower .t-scale { float:right; color:#8b95a1; }
#tower .w-open { color:#7fd36b; }
#tower table { width:100%; border-collapse:collapse; }
#tower th { color:#8b95a1; font-weight:normal; text-align:left; }
#tower td { padding:0 4px 0 0; white-space:nowrap; }
#tower td.pos { text-align:right; width:18px; }
#tower td.gap { text-align:right; width:62px; }
#tower tr { cursor:pointer; }
#tower tr.sel { background:#24303c; }
#tower tr.out { color:#5d6670; }
#tower .chip { display:inline-block; width:8px; height:10px; margin-right:4px; vertical-align:middle; }
#tower .badge { padding:0 3px; }
#tower .b-box { color:#000; background:#e6c84a; }
#tower .b-pit { color:#fff; background:#3a6fd8; }
#tower .b-stop { color:#000; background:#ff8a3d; }
#tower .b-out { color:#000; background:#7fd36b; }
#tower .b-dnf { color:#ddd; background:#555; }
#tower .p-push { color:#ff6b6b; }
#tower .p-save { color:#6bc7ff; }
#tower .p-norm { color:#8b95a1; }
`;
