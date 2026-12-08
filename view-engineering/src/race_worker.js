// race_worker.js — Phase 6D-2: レースを Web Worker で最大速度で計算し、記録を描画側へ送る。
//
// シミュレーションの進め方は 1 通りだけ: step_sim を積み重ねる（状態を作り直す・飛ばす経路はない。
// CLAUDE.md §5）。描画側の再生・早送り・移動は、この記録のどこを見るかを変えるだけで、
// 計算には触れない。よって移動した場合と通常再生はビット一致する（同じ計算そのもの）。

// Phase 6D-3: スレッドが使える環境（crossOriginIsolated と SharedArrayBuffer、pkg-mt あり）では
// スレッド付きビルドを使い、車ごとの処理を複数の Web Worker で並列にする（pool_worker.js）。
// 使えなければ 1 スレッドのビルド（pkg）。どちらも計算は同じで、結果のビットは同じ。
let WasmRace = null;
let threadInfo = { threads: 1, build: 'pkg', reason: '' };
const STACK_SIZE = 2 * 1024 * 1024;

async function loadThreaded(want) {
  const url = new URL('../pkg-mt/sim_wasm_bg.wasm', import.meta.url);
  const module = await WebAssembly.compileStreaming(fetch(url));
  const mod = await import('../pkg-mt/sim_wasm.js');
  const exports = await mod.default({ module_or_path: module, thread_stack_size: STACK_SIZE });
  if (!mod.threads_supported()) throw new Error('pkg-mt はスレッドなしのビルド');
  const memory = exports.memory;
  const ready = [];
  self.__simSpawnPoolWorker = (ptr) => {
    const w = new Worker(new URL('./pool_worker.js', import.meta.url), { type: 'module' });
    ready.push(
      new Promise((resolve, reject) => {
        w.onmessage = (e) => e.data.type === 'ready' && resolve();
        w.onerror = (e) => reject(new Error(e.message ?? 'pool worker error'));
      })
    );
    w.postMessage({ module, memory, ptr, stackSize: STACK_SIZE });
  };
  return { mod, ready, want };
}

async function createRace(m) {
  const want = Math.max(1, Math.min(16, m.threads));
  const canThread = want > 1 && self.crossOriginIsolated && typeof SharedArrayBuffer !== 'undefined';
  if (canThread) {
    try {
      const t = await loadThreaded(want);
      WasmRace = t.mod.WasmRace;
      const r = newRace(m);
      const n = r.enable_threads(want);
      // 全ワーカーが走り始めるまで最初の step を出さない（プールの契約）。
      await Promise.all(t.ready);
      threadInfo = { threads: n, build: 'pkg-mt', reason: '' };
      return r;
    } catch (e) {
      threadInfo.reason = `スレッドなしに戻した: ${e.message ?? e}`;
    }
  } else if (want > 1) {
    threadInfo.reason = 'crossOriginIsolated でないため 1 スレッド（COOP/COEP ヘッダが要る）';
  }
  const mod = await import('../pkg/sim_wasm.js');
  await mod.default();
  WasmRace = mod.WasmRace;
  return newRace(m);
}

// PB2 のレースの設定（sim_session::Pb2Config）。preset 0 は既定（全部オフ、new と同じレース）、
// 1 は PB2 現行（AO1 + AA2 + MM1 + MJ1 オン）。mixed は 4 車種の混成フィールド。
function newRace(m) {
  return WasmRace.with_preset(
    m.trackJson,
    m.specText,
    m.pitText,
    BigInt(m.seed),
    m.arm,
    m.preset ?? 0,
    Boolean(m.mixed)
  );
}

// 記録の間隔 [sim tick]。姿勢は 10 Hz、タイミングは 2 Hz。
export const FRAME_EVERY = 6;
export const STATUS_EVERY = 30;
// レースの長さ（受け入れのレースと同じ 216000 tick + カウントダウン 120）。
const END_TICK = 216120;
// 送る間隔 [ms]。
const POST_MS = 100;

let race = null;
let count = 0;
let stride = 0;
let frameLen = 0;
let statusLen = 0;
let frames = [];
let frameTicks = [];
let statuses = [];
let statusTicks = [];
let lastPost = 0;
let digestAt = new Map();
// 送った抜き（RaceSession::passes）の数。
let passesSent = 0;
const tickTimes = [];

function recordFrame() {
  const t = race.sim_tick();
  const f = new Float32Array(frameLen);
  f.set(race.body_poses(), 0);
  f.set(race.wheel_poses(), count * 7);
  frames.push(f);
  frameTicks.push(t);
  if (t % STATUS_EVERY === 0) {
    // car_status (f64) と、テレメトリ・Driver テレメトリ・表示順・グリーン tick。
    const s = new Float64Array(statusLen);
    let o = 0;
    s.set(race.car_status(), o);
    o += count * stride;
    s.set(race.telemetry(), o);
    o += count * 25;
    s.set(race.driver_telemetry(), o);
    o += count * 12;
    s.set(Float64Array.from(race.classification()), o);
    o += count;
    s[o] = race.green_tick();
    statuses.push(s);
    statusTicks.push(t);
  }
}

function flush(force) {
  const now = performance.now();
  if (!force && now - lastPost < POST_MS) return;
  lastPost = now;
  if (frames.length === 0) return;
  const fbuf = new Float32Array(frames.length * frameLen);
  frames.forEach((f, i) => fbuf.set(f, i * frameLen));
  const sbuf = new Float64Array(statuses.length * statusLen);
  statuses.forEach((s, i) => sbuf.set(s, i * statusLen));
  // 直近の計算速度 [tick/s]（表示用）。
  tickTimes.push([now, race.sim_tick()]);
  while (tickTimes.length > 20) tickTimes.shift();
  const [t0, k0] = tickTimes[0];
  const rate = now > t0 ? ((race.sim_tick() - k0) * 1000) / (now - t0) : 0;
  // 新しく記録された抜き [tick, car, 抜かれた車] x k（読み出しのみ）。
  const passes = race.passes_from(passesSent);
  passesSent = race.pass_count();
  self.postMessage(
    {
      type: 'batch',
      frameTicks: Uint32Array.from(frameTicks),
      frames: fbuf,
      statusTicks: Uint32Array.from(statusTicks),
      statuses: sbuf,
      computed: race.sim_tick(),
      rate,
      passes,
    },
    [fbuf.buffer, sbuf.buffer]
  );
  frames = [];
  frameTicks = [];
  statuses = [];
  statusTicks = [];
}

const channel = new MessageChannel();
channel.port1.onmessage = () => {
  // 1 回に約 60 tick（約 0.25 s）。メッセージを受け取れるよう、合間に制御を返す。
  for (let k = 0; k < 10 && race.sim_tick() < END_TICK; k += 1) {
    race.step_sim(FRAME_EVERY);
    recordFrame();
    const t = race.sim_tick();
    if (digestAt.has(t)) {
      self.postMessage({ type: 'digest', tick: t, digest: race.state_digest() });
      digestAt.delete(t);
    }
  }
  if (race.sim_tick() < END_TICK) {
    flush(false);
    channel.port2.postMessage(0);
  } else {
    flush(true);
    self.postMessage({ type: 'done', computed: race.sim_tick() });
  }
};

self.onmessage = async (ev) => {
  const m = ev.data;
  if (m.type === 'start') {
    race = await createRace(m);
    // 確認用（`?retire=`）: 最初の step_sim の前に。
    for (const [car, tick] of m.retire ?? []) race.schedule_retire(car, tick);
    count = race.vehicle_count();
    stride = race.car_status_stride();
    frameLen = count * (7 + 28);
    statusLen = count * (stride + 25 + 12 + 1) + 1;
    self.postMessage({
      type: 'meta',
      count,
      stride,
      frameEvery: FRAME_EVERY,
      statusEvery: STATUS_EVERY,
      endTick: END_TICK,
      pitWindow: Array.from(race.pit_window_s()),
      pitStrip: race.pit_lane_strip(2.0),
      pitBoxes: race.pit_boxes(),
      racingLine: race.sample_racing_line(m.lineStep),
      targetSpeed: race.sample_target_speed(m.lineStep),
      trackLength: race.track_length(),
      threadInfo,
    });
    recordFrame();
    flush(true);
    channel.port2.postMessage(0);
  } else if (m.type === 'digest') {
    // tick m.tick（FRAME_EVERY の倍数）に着いたときの state_digest を返す。
    if (race && race.sim_tick() === m.tick) {
      self.postMessage({ type: 'digest', tick: m.tick, digest: race.state_digest() });
    } else {
      digestAt.set(m.tick, true);
    }
  }
};
