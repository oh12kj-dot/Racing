import csv, glob, itertools, re, sys, os

D = sys.argv[1]
rows = []
for f in sorted(glob.glob(os.path.join(D, '*led.ledger.csv'))):
    tag = os.path.basename(f)[:10]
    summ = open(f.replace('.ledger.csv', '.summary.txt'), encoding='utf-8').read()
    m = re.search(r'criterion 11 .*?\[(.*?)\]', summ)
    exc = []
    if m:
        for e in m.group(1).split(';'):
            mm = re.search(r'car (\d+) tick (\d+) s ([\d.]+)', e)
            if mm:
                exc.append((int(mm.group(1)), int(mm.group(2)), float(mm.group(3))))
    for r in csv.DictReader(open(f)):
        r['race'] = tag
        for k in ['gap', 'gap_prev', 'v', 'v_opp', 'a_str', 'c_corner', 'd_brake', 'min_ds', 'dt_at_min']:
            r[k] = float(r[k])
        for k in ['car', 'opp', 'entry', 'exit']:
            r[k] = int(r[k])
        for k in ['q', 'complete', 'abort', 'contact', 'in_zone', 'dive']:
            r[k] = r[k] in ('true', '1')
        r['run'] = (r['gap_prev'] - r['gap']) / 0.5
        r['tg'] = r['gap'] / max(r['v'], 1.0)
        r['tg_close'] = (r['gap_prev'] / max(r['v'], 1.0) - r['tg']) / 0.5
        r['dv'] = r['v'] - r['v_opp']
        r['exc'] = any(c == r['car'] and r['entry'] <= t <= r['exit'] + 120 for c, t, s in exc)
        rows.append(r)
    print(tag, 'attacks', sum(1 for r in rows if r['race'] == tag), 'excursions', len(exc),
          'by attackers', sum(1 for c, t, s in exc if any(r['race'] == tag and r['car'] == c and r['entry'] <= t <= r['exit'] + 120 for r in rows)))

N = len(rows)
Q = [r for r in rows if r['q']]
print('attacks', N, 'Q', len(Q), 'complete', sum(r['complete'] for r in rows),
      'contact', sum(r['contact'] for r in rows), 'exc-attacks', sum(r['exc'] for r in rows))
feats = ['gap', 'run', 'tg', 'tg_close', 'dv', 'a_str', 'c_corner', 'd_brake']
def show(lab, sel):
    print(f'{lab:12s}', ' '.join(f'{k}={sum(r[k] for r in sel)/max(len(sel),1):.2f}' for k in feats))
show('Q mean', Q)
show('nonQ mean', [r for r in rows if not r['q']])
print('Q rows:')
for r in Q:
    print(' ', r['race'], r['car'], r['opp'], r['kind'], 'zone', r['in_zone'], 'dive', r['dive'],
          ' '.join(f'{k}={r[k]:.2f}' for k in feats), 'complete', r['complete'], 'contact', r['contact'], 'exc', r['exc'])

# single and pairwise threshold predicates: keep >= 80 % of Q, drop >= 80 % of the rest
def preds():
    for k in feats:
        vals = sorted(set(round(r[k], 2) for r in rows if r[k] == r[k]))
        for v in vals:
            yield (f'{k}>={v}', lambda r, k=k, v=v: r[k] >= v)
            yield (f'{k}<={v}', lambda r, k=k, v=v: r[k] <= v)
    for b in ['in_zone', 'dive']:
        yield (b, lambda r, b=b: r[b])
        yield ('not ' + b, lambda r, b=b: not r[b])
    yield ('kind=Braking', lambda r: 'Braking' in r['kind'])
    yield ('kind=Straight', lambda r: 'Straight' in r['kind'])

P = list(preds())
nonQ = [r for r in rows if not r['q']]
def score(f):
    kq = sum(1 for r in Q if f(r)) / max(len(Q), 1)
    dn = sum(1 for r in nonQ if not f(r)) / max(len(nonQ), 1)
    return kq, dn
singles = []
for n, f in P:
    kq, dn = score(f)
    if kq >= 0.8:
        singles.append((dn, kq, n, f))
singles.sort(key=lambda x: -x[0])
print('best singles (keep Q >= 80 %):')
for dn, kq, n, f in singles[:10]:
    print(f'  {n:24s} keepQ {kq:.2f} drop-rest {dn:.2f}')
best = []
top = [s for s in singles[:200]]
for (d1, k1, n1, f1), (d2, k2, n2, f2) in itertools.combinations(top, 2):
    g = lambda r, f1=f1, f2=f2: f1(r) and f2(r)
    kq, dn = score(g)
    if kq >= 0.8:
        best.append((dn, kq, n1 + ' & ' + n2))
best.sort(key=lambda x: -x[0])
print('best pairs:')
for dn, kq, n in best[:10]:
    print(f'  {n:50s} keepQ {kq:.2f} drop-rest {dn:.2f}')
