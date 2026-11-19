# Overtaking v3, step 2: the passing moves on the Pressure hold (exploration, 2026-11-19)

Asked by the user ("抜く動きを続けて"). Step 1 (`overtaking-v3-step1.md`) made the follower stay close: Pressure hold, on by default. This step turns the v2 attack machinery on (`PB2_ATTACK=1`, exploration only) on top of it.

## Change made first (attack-only, default unchanged)

Step 1 audit note 2: after a suppression longer than the held-up window (a pit stop, a long yellow), the Pressure windows (`held_up`, `surplus`, `closing`) and the calm count are cleared, so neither Pressure nor a commit acts on old evidence.
- It acts only when the attack machinery is present (`i.attack.is_some()`) and the hold is on, so default races are unchanged.
- sim-driver: 371 passed.

## Runs (12 strategy-arm races each; races 7-12 are the mixed field)

| run | position swaps off the pit road | attacks started | completed | Q reached | line gap < 0.5 s | rear-ends | races failing a criterion |
|---|---|---|---|---|---|---|---|
| attacks off (run 4 of step 1) | 46 (3.8 per race) | - | - | - | 11.7% | 0 | 2 |
| attacks on | 34 (2.8) | 2,955 (227-297 per race) | 2 | about 3 per race | 16.5% | 5 | 6 |
| attacks on, BoP field (races 7-12) | 41 (6.8) | 1,508 | 1 | 4-9 per race | 16.4% | 3 | 4 of 6 |
| attacks and pressure mistakes on | 59 (4.9) | 3,078 | 1 | 1-9 per race | 16.9% | 2 | 3 |

- **v2 had 20-38 attacks per race. Now there are about 250**, because Pressure lasts. Nearly every one aborts at the conflict station without Q: 236-295 aborts per race, 0 by the turn-in rule.
- **All attacks are the braking kind (a late-braking dive). None is the straight kind.**
- **Pressure mistakes now happen about 130 times per race** (v2: 10-18), because the pressure lasts. They still do not turn into completed passes.

## Why the attacks do not complete (ledger `PB2_LEDGER=1`, BoP races 7-12, 1,507 attacks)

- **At commit:** the bumper gap is a median of 13.8 m (p10 9.2, p90 18.3), about 0.29 s, which is close; the closing is 0.65 m/s; the braking point is about 170 m ahead.
- **Needed and available:**
  - to reach Q (the nose 1 m past the other car's tail) the attacker must gain about 15 m before the conflict station;
  - from 0.65 m/s over about 3.5 s it gains about 2 m, and later braking adds about 6 m (v2: the braking-skill difference, 5.8 m);
  - so about 8 m, short of 15 m. This is v2's F2, now from a closer start.
- **The minimum centre distance during an attack is a median 9.3 m.** It goes below one car length in 64 of 1,507.
- **Location:** commits cluster at s 0-200 and s 1200-1800 (the twisty part). None starts on the main straight (s 273-958).

## Why the straight (slipstream) commit never fires (code reading, `engagement.rs` `try_attack`)

A straight commit needs all of these:
1. a power-limited station with a felt wake (`cd_mult <= 0.97`);
2. the gap inside the tow window, `0 < gap <= g_pair + 5 m` (about 16 m at 60 m/s);
3. a measured drive `max(closing over 0.5 s, A_str) >= 1.0 m/s`;
4. with the live switch, the same closing as a real run, and the next braking point within `T_PULL_S` = 2 s.

**In the tow, the gap law holds the follower to the leader's speed.** So the measured closing is about zero, and condition 3 fails: 279,278 ticks refused for no advantage in one race, 258,349 for not being in the tow.
- v2 measured the tow at about +3.3 m/s at 60 m/s (`overtaking-v2.md` 6.20). The model has the speed, but the attacker is never allowed to use it.
- After a lead's mistake the follower leaves the corner faster, but the late-pull-out rule (condition 4) waits for the braking point within 2 s. By then the gap law has taken the closing away.

## Where this leaves the work

The blocker has moved from closing up to deciding to pull out.
- A real attacker decides from the speed it could carry: the tow surplus, or the exit advantage after a mistake.
- The model decides from the closing it measures under its own gap regulation, and that regulation removes the closing.

**A design candidate, not made:** let the straight commit read the tow surplus the follower would have without the gap law (`v_free` with the tow, against the opponent's speed), instead of the regulated closing. Pull out when that surplus, carried to the next braking point, reaches Q. Keep the existing gates (tow window, side gates G and T, the conflict station, the bail-out).

This is a frozen-crate behaviour change to the attack machinery, which v2 left stopped by the user's decision.

## Building the straight-pass fix (the user's "Yes, build it"): what the evidence showed first

**Check 1: is the slipstream too weak?** The model's maximum drag reduction is 15% at 5 m (centre to centre), fading to zero at 40 m. Sources put close-range drag reduction at about 20-40%:
- the NC State platooning thesis, with early 3/8-scale tests at 37% for the trailing car;
- the SimScale CFD example, about 22%;
- the NASCAR CFD study, with some reduction even at three car lengths.
- So `World::set_wake_drag_reduction` (runner `PB2_WAKE_DRAG`, default 0.15, bitwise) was added, and the 12 attack races were run at 0.30.
- **Result: no change.** 3,293 attacks, 1 completion, Q reached 1-12 times per race, closing at commit 0.33 m/s (was 0.65), gap at commit 13.0 m. The tow's extra speed is absorbed by the gap law, which holds the follower at the pair gap.

**Check 2: what the drive gate reads** (ledger, wake 0.30):
- The held surplus `A_str` at commit has a median of 1.14 m/s and is above zero in 45% of commits.
- But `A_str` is `v_free - v` on ticks where the opponent binds. Free-air cars run 1.4-1.6 m/s below `v_free` as well (step 1, 3.5), because that is how the target sits against the actual speed. So `A_str` reports the target offset, not an advantage over the opponent.
- **"0 straight commits" is mostly a label.** 1,304 of the 3,293 attacks start outside the dive window, on straights. They are labelled Braking because `A_str` exceeds the measured closing.
- **They start on a false advantage.** The true closing is 0.3-0.65 m/s, so the attacker pulls out, loses the tow, gains nothing and aborts at the conflict station. That is the source of the roughly 250 aborts per race.

**Reading:**
- The straight-pass decision does not lack a tow measure. It uses a false one (`A_str`), and the true advantage between cars in a train is only a few tenths of a m/s.
- Replacing `A_str` with a true advantage would remove most of the pointless attacks, which is safer and more realistic. It would not create passes by itself, because between equal-pace cars there is nothing to pass with.
- **Passes need real speed differences between the two cars, and the field does not have them today** (step 0 and step 1: race pace converges; tyre offsets rarely meet).
- The levers are:
  - a larger car spread (BoP shape);
  - different strategies, so that fresh-tyre cars meet old-tyre cars;
  - a wider driver spread on worn tyres;
  - mistakes that cost the defender more.
- Which of these to pursue is the user's decision.
