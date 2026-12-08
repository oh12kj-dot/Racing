// race_replay.js — Phase 6D-2: Worker の記録を再生する（描画側）。
//
// main.js からは WasmRace と同じ読み出しメソッドを持つ物として見える。`step_sim(n)` は
// シミュレーションを進めず、見ている時刻を n tick 進めるだけ（計算は Worker が最大速度で先行する）。
// 姿勢は 10 Hz の記録を補間し、タイミングは 2 Hz の記録の直近を使う。

const PAGE = 600; // 1 ページあたりの記録数

class Pages {
  constructor(len, Ctor) {
    this.len = len;
    this.Ctor = Ctor;
    this.pages = [];
    this.n = 0;
  }
  push(buf, count) {
    for (let i = 0; i < count; i += 1) {
      const p = Math.floor(this.n / PAGE);
      if (!this.pages[p]) this.pages[p] = new this.Ctor(PAGE * this.len);
      this.pages[p].set(buf.subarray(i * this.len, (i + 1) * this.len), (this.n % PAGE) * this.len);
      this.n += 1;
    }
  }
  get(k) {
    const p = this.pages[Math.floor(k / PAGE)];
    const o = (k % PAGE) * this.len;
    return p.subarray(o, o + this.len);
  }
}

export class RaceReplay {
  /** Worker を起動し、meta が届いたら解決する。 */
  static start({ trackJson, specText, pitText, seed, arm, retire, lineStep, threads, preset, mixed }) {
    const worker = new Worker(new URL('./race_worker.js', import.meta.url), { type: 'module' });
    return new Promise((resolve, reject) => {
      const replay = new RaceReplay(worker);
      worker.onerror = (e) => reject(new Error(e.message ?? 'worker error'));
      worker.onmessage = (ev) => {
        if (ev.data.type === 'meta') {
          replay.setMeta(ev.data);
          worker.onmessage = (e2) => replay.onMessage(e2.data);
          resolve(replay);
        }
      };
      worker.postMessage({
        type: 'start',
        trackJson,
        specText,
        pitText,
        seed: String(seed),
        arm,
        retire: retire ?? [],
        lineStep,
        threads: threads ?? 1,
        preset: preset ?? 0,
        mixed: Boolean(mixed),
      });
    });
  }

  constructor(worker) {
    this.worker = worker;
    this.viewTick = 0;
    this.computed = 0;
    this.rate = 0;
    this.done = false;
    this.paused = false;
    this.pending = null; // { target, from }
    this.digestWaiters = new Map();
    // 完了した抜き（計算済みの範囲）。{ tick, car, opp }。
    this.passes = [];
  }

  setMeta(m) {
    this.meta = m;
    this.count = m.count;
    this.stride = m.stride;
    this.frameLen = m.count * 35;
    this.statusLen = m.count * (m.stride + 25 + 12 + 1) + 1;
    this.frames = new Pages(this.frameLen, Float32Array);
    this.status = new Pages(this.statusLen, Float64Array);
  }

  onMessage(m) {
    if (m.type === 'batch') {
      this.frames.push(m.frames, m.frameTicks.length);
      this.status.push(m.statuses, m.statusTicks.length);
      this.computed = m.computed;
      this.rate = m.rate;
      const p = m.passes ?? [];
      for (let i = 0; i + 2 < p.length; i += 3) this.passes.push({ tick: p[i], car: p[i + 1], opp: p[i + 2] });
      if (this.pending && this.computed >= this.pending.target) {
        this.viewTick = this.pending.target;
        this.pending = null;
      }
    } else if (m.type === 'done') {
      this.done = true;
      this.computed = m.computed;
    } else if (m.type === 'digest') {
      const w = this.digestWaiters.get(m.tick);
      if (w) {
        w(m.digest);
        this.digestWaiters.delete(m.tick);
      }
    }
  }

  /** 記録済みの最後の tick（姿勢のある最後の記録）。 */
  get edge() {
    return (this.frames.n - 1) * this.meta.frameEvery;
  }

  /** `tick` へ移動する。まだ計算していなければ、着くまで計算の先端を見せて待つ。 */
  seek(tick) {
    const t = Math.max(0, Math.min(tick, this.meta.endTick));
    if (t <= this.edge) {
      this.viewTick = t;
      this.pending = null;
    } else {
      this.pending = { target: t, from: this.edge };
      this.viewTick = this.edge;
    }
  }

  /** 移動待ちの進み具合（0..1）。待っていなければ null。 */
  get pendingProgress() {
    if (!this.pending) return null;
    const { target, from } = this.pending;
    return Math.max(0, Math.min(1, (this.edge - from) / Math.max(1, target - from)));
  }

  /** Worker が tick `t`（6 の倍数、まだ先）に着いたときの state_digest。 */
  digestAt(t) {
    return new Promise((resolve) => {
      this.digestWaiters.set(t, resolve);
      this.worker.postMessage({ type: 'digest', tick: t });
    });
  }

  // ---- WasmRace と同じ読み出し（見ている時刻の値）----

  step_sim(n) {
    if (this.paused) return;
    if (this.pending) {
      this.viewTick = this.edge;
      return;
    }
    this.viewTick = Math.min(this.viewTick + n, this.edge);
  }

  sim_tick() {
    return Math.floor(this.viewTick);
  }
  tick() {
    return this.sim_tick() * 4;
  }
  vehicle_count() {
    return this.count;
  }
  track_length() {
    return this.meta.trackLength;
  }
  car_status_stride() {
    return this.stride;
  }
  pit_window_s() {
    return this.meta.pitWindow;
  }
  pit_lane_strip() {
    return this.meta.pitStrip;
  }
  pit_boxes() {
    return this.meta.pitBoxes;
  }
  sample_racing_line() {
    return this.meta.racingLine;
  }
  sample_target_speed() {
    return this.meta.targetSpeed;
  }

  /** 見ている時刻の前後 2 記録と補間係数。 */
  framePair() {
    const fe = this.meta.frameEvery;
    const x = Math.min(this.viewTick, this.edge) / fe;
    const k0 = Math.floor(x);
    const k1 = Math.min(k0 + 1, this.frames.n - 1);
    return [this.frames.get(k0), this.frames.get(k1), x - k0];
  }

  /** 姿勢（[x,y,z, qx,qy,qz,qw] の並び）を補間する。位置は線形、回転は最短向きの正規化線形。 */
  lerpPoses(offset, n) {
    const [a, b, u] = this.framePair();
    const out = new Float64Array(n * 7);
    for (let i = 0; i < n; i += 1) {
      const o = offset + i * 7;
      for (let k = 0; k < 3; k += 1) out[i * 7 + k] = a[o + k] + (b[o + k] - a[o + k]) * u;
      let dot = 0;
      for (let k = 3; k < 7; k += 1) dot += a[o + k] * b[o + k];
      const sgn = dot < 0 ? -1 : 1;
      let norm = 0;
      for (let k = 3; k < 7; k += 1) {
        const q = a[o + k] + (sgn * b[o + k] - a[o + k]) * u;
        out[i * 7 + k] = q;
        norm += q * q;
      }
      norm = Math.sqrt(norm) || 1;
      for (let k = 3; k < 7; k += 1) out[i * 7 + k] /= norm;
    }
    return out;
  }

  body_poses() {
    return this.lerpPoses(0, this.count);
  }
  wheel_poses() {
    return this.lerpPoses(this.count * 7, this.count * 4);
  }

  /** 見ている時刻以前の最後のタイミング記録。 */
  statusRow() {
    const k = Math.min(
      Math.floor(Math.min(this.viewTick, this.edge) / this.meta.statusEvery),
      this.status.n - 1
    );
    return this.status.get(Math.max(0, k));
  }
  car_status() {
    return this.statusRow().subarray(0, this.count * this.stride);
  }
  telemetry() {
    const o = this.count * this.stride;
    return this.statusRow().subarray(o, o + this.count * 25);
  }
  driver_telemetry() {
    const o = this.count * (this.stride + 25);
    return this.statusRow().subarray(o, o + this.count * 12);
  }
  classification() {
    const o = this.count * (this.stride + 25 + 12);
    return this.statusRow().subarray(o, o + this.count);
  }
  green_tick() {
    return this.statusRow()[this.statusLen - 1];
  }
  /** World::standings と同じ規則（laps, s の降順）。 */
  standings() {
    const st = this.car_status();
    const ids = [...Array(this.count).keys()];
    ids.sort((a, b) => st[b * this.stride + 2] - st[a * this.stride + 2] || st[b * this.stride + 3] - st[a * this.stride + 3]);
    return ids;
  }
}
