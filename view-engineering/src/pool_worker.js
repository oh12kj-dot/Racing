// pool_worker.js — Phase 6D-3: sim-core の StepPool のワーカー 1 本（race_worker.js が起動する）。
//
// レース Worker と同じ WebAssembly モジュールと共有メモリで初期化し、`pool_worker_entry(ptr)` で
// プールのワーカーループに入る（プールが閉じるまで戻らない）。ここで計算するのは車ごとの処理だけで、
// 何を計算するかはプールが決める（どのスレッドが受け持っても結果のビットは同じ）。

self.onmessage = async (ev) => {
  const { module, memory, ptr, stackSize } = ev.data;
  const mod = await import('../pkg-mt/sim_wasm.js');
  await mod.default({ module_or_path: module, memory, thread_stack_size: stackSize });
  self.postMessage({ type: 'ready' });
  mod.pool_worker_entry(ptr);
};
