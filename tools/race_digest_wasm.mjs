// WASM side of crates/sim-wasm/examples/race_digest.rs (Phase 6D-4): the same race from the
// single-thread package view-engineering/pkg, the same output lines.
// Usage (repository root): node tools/race_digest_wasm.mjs <tick> [seed hex] [arm] [every]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const mod = await import(pathToFileURL(path.join(root, 'view-engineering/pkg/sim_wasm.js')).href);
mod.initSync({ module: fs.readFileSync(path.join(root, 'view-engineering/pkg/sim_wasm_bg.wasm')) });
const rd = (p) => fs.readFileSync(path.join(root, p), 'utf8');
const tick = Number(process.argv[2] ?? 3600);
const seed = BigInt('0x' + (process.argv[3] ?? '6C0A0051').replace(/^0x/i, ''));
const arm = Number(process.argv[4] ?? 1);
const every = Number(process.argv[5] ?? 0);
const r = new mod.WasmRace(
  rd('assets/tracks/aoyama_ring.track.json'),
  rd('assets/vehicles/gt_proto_a.spec.json'),
  rd('assets/tracks/aoyama_ring.pit.json'),
  seed,
  arm
);
if (process.env.RACE_DUMP) {
  // Every value of the digest at tick 0, as bits (same lines as the native example).
  const bits = (x) => {
    const b = new DataView(new ArrayBuffer(8));
    b.setFloat64(0, x);
    return b.getBigUint64(0).toString(16).padStart(16, '0');
  };
  const out = [];
  for (const [name, v] of [
    ['body', r.body_poses()],
    ['wheel', r.wheel_poses()],
    ['tele', r.telemetry()],
    ['status', r.car_status()],
    ['line', r.sample_racing_line(2.0)],
    ['vtarget', r.sample_target_speed(2.0)],
  ]) {
    v.forEach((x, i) => out.push(`${name} ${i} ${bits(x)}`));
  }
  console.log(out.join('\n'));
  process.exit(0);
}
if (every > 0) console.log(`tick ${r.sim_tick()} digest ${r.state_digest()}`);
while (r.sim_tick() < tick) {
  const step = every > 0 ? Math.min(every, tick - r.sim_tick()) : Math.min(1024, tick - r.sim_tick());
  r.step_sim(step);
  if (every > 0 || r.sim_tick() === tick) console.log(`tick ${r.sim_tick()} digest ${r.state_digest()}`);
}
