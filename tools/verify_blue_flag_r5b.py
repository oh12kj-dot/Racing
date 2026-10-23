"""Independent exact verification of the R5B algebra observation (standard library only).

Recomputes P1/P2 with exact binary64 round-to-nearest-even semantics (every fl() step
is a Fraction computed exactly and converted by float(Fraction), which is correctly
rounded), the monotone polygon test and the exact initial jump J1/J2 for all profiles,
compares every field with profiles-r5b.csv, then re-derives every candidate row from
the closed raw.csv and recounts all of summary.json.
"""
import argparse
import csv
import hashlib
import json
from fractions import Fraction
from pathlib import Path

OUTCOMES = ['R5B_PASS', 'R5B_POLYGON_REJECT', 'R5B_JUMP_REJECT', 'R5B_SPAN_INVALID']
LIMIT = Fraction(1e-10)
SEARCH = 16


def digest(path):
    h = hashlib.sha256()
    with Path(path).open('rb') as stream:
        for block in iter(lambda: stream.read(4 * 1024 * 1024), b''):
            h.update(block)
    return h.hexdigest()


def fl(q):
    return float(q)  # correctly rounded (round-to-nearest-even) conversion of an exact rational


def mul(a, b):
    return fl(Fraction(a) * Fraction(b))


def div(a, b):
    return fl(Fraction(a) / Fraction(b))


def add(a, b):
    return fl(Fraction(a) + Fraction(b))


def bits(x):
    return float(x).hex()


def build(y, d, e, end, h, side):
    """Independent R5B certification. Returns (outcome, p, poly, j1, j2) with exact Fractions."""
    if not (h > 0.0 and side in (1.0, -1.0)):
        return 'R5B_SPAN_INVALID', [y, y, y, end, end, end], [False] * 3, None, None
    b = mul(h, d)
    c = mul(mul(mul(h, h), e), 0.5)
    p1 = add(y, div(b, 5.0))
    p2 = add(add(y, div(mul(2.0, b), 5.0)), div(c, 10.0))
    p = [y, p1, p2, end, end, end]
    if side > 0:
        poly = [p[1] > p[0], p[2] >= p[1], p[3] >= p[2]]
    else:
        poly = [p[1] < p[0], p[2] <= p[1], p[3] <= p[2]]
    fr = [Fraction(x) for x in p]
    j1 = 5 * (fr[1] - fr[0]) - Fraction(h) * Fraction(d)
    j2 = 20 * (fr[2] - 2 * fr[1] + fr[0]) - Fraction(h) * Fraction(h) * Fraction(e)
    if not all(poly):
        outcome = 'R5B_POLYGON_REJECT'
    elif abs(j1) <= LIMIT and abs(j2) <= LIMIT:
        outcome = 'R5B_PASS'
    else:
        outcome = 'R5B_JUMP_REJECT'
    return outcome, p, poly, j1, j2


def comps(text):
    return [float(x) for x in text.split(';')] if text else []


def tally_new():
    return {'cand': [0] * 4, 'ideal': [[0, 0] for _ in range(4)], 'screen': [[0, 0] for _ in range(4)],
            'sp': 0, 'sn': 0, 'seen': set()}


def merge(cells, profile_outcome):
    agg = tally_new()
    for c in cells:
        for o in range(4):
            agg['cand'][o] += c['cand'][o]
            for t in range(2):
                agg['ideal'][o][t] += c['ideal'][o][t]
                agg['screen'][o][t] += c['screen'][o][t]
        agg['sp'] += c['sp']
        agg['sn'] += c['sn']
        agg['seen'] |= c['seen']
    prof = [0] * 4
    for pid in agg['seen']:
        prof[profile_outcome[pid]] += 1
    agg['prof'] = prof
    return agg


def as4(x):
    return {OUTCOMES[i]: x[i] for i in range(4)}


def ascross(x):
    return {OUTCOMES[i]: {'false': x[i][0], 'true': x[i][1]} for i in range(4)}


def agg_dict(a):
    return {'profiles': as4(a['prof']), 'candidates': as4(a['cand']), 'ideal_nonreversal': ascross(a['ideal']),
            'ideal_plus_sampled_screen': ascross(a['screen']), 'searches_with_pass': a['sp'],
            'searches_without_pass': a['sn']}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--directory', type=Path, default=Path('target/blue-flag-r5b'))
    parser.add_argument('--input', type=Path, default=Path('target/blue-flag-forward-settling'))
    parser.add_argument('--manifest', type=Path,
                        default=Path('docs/evidence/blue-flag-forward-settling/manifest.json'))
    args = parser.parse_args()
    d = args.directory

    manifest = json.loads(args.manifest.read_text(encoding='utf-8'))
    expected = {Path(o['path'].replace('\\', '/')).name: o['sha256'] for o in manifest['outputs']}
    pre = json.loads((d / 'preflight.json').read_text(encoding='utf-8'))
    assert pre['status'] == 'PREFLIGHT_IDENTITY_OK'
    for name, key in (('profiles.csv', 'profiles_sha256'), ('raw.csv', 'raw_sha256')):
        got = digest(args.input / name)
        assert got == expected[name] == pre[key], f'input identity {name}'
    print('input identity OK', flush=True)

    # ---- profiles ----
    rows_in = []
    with (args.input / 'profiles.csv').open(newline='') as stream:
        for row in csv.DictReader(stream):
            assert int(row['id']) == len(rows_in)
            rows_in.append(row)
    assert len(rows_in) == 7392
    with (d / 'profiles-r5b.csv').open(newline='') as stream:
        rows_out = list(csv.DictReader(stream))
    assert len(rows_out) == 7392
    profile_outcome = []
    fields_checked = 0
    max_j1 = max_j2 = Fraction(0)
    max_j1_float = max_j2_float = 0.0
    approx_mismatch = 0
    for i, (src, out) in enumerate(zip(rows_in, rows_out)):
        y, de, e, end, h, side = (float(src[k]) for k in ('y', 'd', 'e', 'end', 'span', 'side'))
        outcome, p, poly, j1, j2 = build(y, de, e, end, h, side)
        assert int(out['id']) == i and float(out['side']) == side
        assert out['outcome'] == outcome, (i, out['outcome'], outcome)
        for k in range(6):
            assert bits(float(out[f'p{k}'])) == bits(p[k]), (i, k)
        assert [out['poly_p1'], out['poly_p2'], out['poly_p3']] == [str(v).lower() for v in poly], i
        c1, c2 = comps(out['j1_components']), comps(out['j2_components'])
        if j1 is None:
            assert c1 == [] and c2 == []
        else:
            # Exact equality of the Rust expansion value with the independent Fraction value.
            assert sum((Fraction(x) for x in c1), Fraction(0)) == j1, (i, 'J1 exact')
            assert sum((Fraction(x) for x in c2), Fraction(0)) == j2, (i, 'J2 exact')
            # Rust's reporting value is |sum of expansion components, smallest first|.
            assert float(out['j1']) == abs(sum(c1)) and float(out['j2']) == abs(sum(c2)), i
            approx_mismatch += float(out['j1']) != float(abs(j1)) or float(out['j2']) != float(abs(j2))
            if outcome == 'R5B_PASS':
                max_j1, max_j2 = max(max_j1, abs(j1)), max(max_j2, abs(j2))
                max_j1_float = max(max_j1_float, float(out['j1']))
                max_j2_float = max(max_j2_float, float(out['j2']))
        fields_checked += 16
        profile_outcome.append(OUTCOMES.index(outcome))
    print('profiles verified', flush=True)

    # ---- candidates ----
    summary = json.loads((d / 'summary.json').read_text(encoding='utf-8'))
    cells = {}
    total_cand = [0] * 4
    searches = 0
    group = []
    n = 0
    with (args.input / 'raw.csv').open(newline='') as raw_stream, (d / 'candidates-r5b.csv').open(newline='') as cs:
        raw = csv.reader(raw_stream)
        cand = csv.reader(cs)
        rh = next(raw)
        ch = next(cand)
        ri = {name: k for k, name in enumerate(rh)}
        ci = {name: k for k, name in enumerate(ch)}
        for r, c in zip(raw, cand):
            assert len(r) == len(rh) and len(c) == len(ch)
            pid = int(r[ri['profile_id']])
            assert int(c[ci['id']]) == n and int(c[ci['profile_id']]) == pid
            assert int(c[ci['search']]) == n // SEARCH
            o = profile_outcome[pid]
            assert c[ci['outcome']] == OUTCOMES[o]
            for name in ('v', 'rt', 'side', 'phase', 'start_s', 'ideal_nonreversal', 'ideal_plus_sampled_screen',
                         'proof_failure', 'scalar_interval_status', 'body_interval_status', 'full_certificate'):
                assert c[ci[name]] == r[ri[name]], (n, name)
            assert r[ri['scalar_interval_status']] == 'SCALAR_UNCERTIFIED'
            assert r[ri['body_interval_status']] == 'BODY_UNCERTIFIED' and r[ri['full_certificate']] == 'false'
            assert 'SPAN_INVALID' not in r[ri['proof_failure']]
            src = rows_in[pid]
            for name in ('y', 'd', 'e', 'end', 'span'):
                assert r[ri[name]] == src[name]
            assert float(r[ri['side']]) == float(src['side'])
            ideal = r[ri['ideal_nonreversal']] == 'true'
            screen = r[ri['ideal_plus_sampled_screen']] == 'true'
            key = (r[ri['v']], r[ri['rt']], r[ri['side']], r[ri['phase']])
            cell = cells.setdefault(key, tally_new())
            cell['cand'][o] += 1
            cell['ideal'][o][ideal] += 1
            cell['screen'][o][screen] += 1
            cell['seen'].add(pid)
            total_cand[o] += 1
            group.append((o, key, r[ri['start_s']]))
            n += 1
            if len(group) == SEARCH:
                assert len({(g[1], g[2]) for g in group}) == 1
                if any(g[0] == 0 for g in group):
                    cells[key]['sp'] += 1
                else:
                    cells[key]['sn'] += 1
                searches += 1
                group = []
            if n % 500000 == 0:
                print(f'candidates verified {n}', flush=True)
        assert next(raw, None) is None and next(cand, None) is None
    assert n == 2503008 and not group and searches == 156438

    keys = list(cells)
    total = merge(cells.values(), profile_outcome)
    assert summary['candidates'] == n and summary['profiles'] == 7392
    assert summary['profile_outcomes'] == as4([profile_outcome.count(i) for i in range(4)])
    assert summary['candidate_outcomes'] == as4(total_cand) == as4(total['cand'])
    assert summary['span_invalid_rows'] == 0
    assert summary['ideal_nonreversal_crosstab'] == ascross(total['ideal'])
    assert summary['R5B_ALGEBRA_WITH_PRIOR_IDEAL_SCREEN'] == ascross(total['screen'])
    assert summary['representation_disagreement'] == total['ideal'][0][0]
    assert summary['searches'] == {'total': searches, 'with_pass': total['sp'], 'without_pass': total['sn']}
    jump = summary['jump']
    assert float(jump['max_j1_over_pass_profiles']) == max_j1_float
    assert float(jump['max_j2_over_pass_profiles']) == max_j2_float
    assert jump['jump_reject_profiles'] == profile_outcome.count(2) and jump['jump_reject_candidates'] == total_cand[2]
    assert summary['scalar_uncertified'] == summary['body_uncertified'] == n and summary['full_certificate_true'] == 0
    assert summary['evaluator_consistency']['violations'] == 0
    assert summary['evaluator_consistency']['pass_profiles_checked'] == profile_outcome.count(0)
    expect_cells = []
    for k in keys:
        a = merge([cells[k]], profile_outcome)
        expect_cells.append({'v': k[0], 'rt': k[1], 'side': k[2], 'phase': k[3], **agg_dict(a)})
    assert summary['cells'] == expect_cells
    configs = list(dict.fromkeys(k[:3] for k in keys))
    expect_configs = [{'v': c[0], 'rt': c[1], 'side': c[2],
                       **agg_dict(merge([cells[k] for k in keys if k[:3] == c], profile_outcome))} for c in configs]
    assert summary['configurations'] == expect_configs
    phases = list(dict.fromkeys(k[3] for k in keys))
    expect_phases = [{'phase': p, **agg_dict(merge([cells[k] for k in keys if k[3] == p], profile_outcome))}
                     for p in phases]
    assert summary['phases'] == expect_phases
    print('candidate recount OK', flush=True)

    result = {
        'status': 'PASS_INDEPENDENT_EXACT_VERIFICATION',
        'profiles': 7392,
        'profile_fields_compared': fields_checked,
        'candidates': n,
        'searches': searches,
        'profile_outcomes': as4([profile_outcome.count(i) for i in range(4)]),
        'candidate_outcomes': as4(total_cand),
        'max_exact_j1_over_pass': float(max_j1),
        'max_exact_j2_over_pass': float(max_j2),
        'reporting_value_not_correctly_rounded_profiles': approx_mismatch,
        'files': [{'name': name, 'sha256': digest(d / name)} for name in
                  ('preflight.json', 'profiles-r5b.csv', 'candidates-r5b.csv', 'summary.json')],
    }
    print(json.dumps(result, indent=2), flush=True)
    (d / 'verification.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')


if __name__ == '__main__':
    main()
