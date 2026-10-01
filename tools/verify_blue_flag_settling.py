"""Read-only exhaustive accounting and identity checks for settling evidence."""
import argparse
import csv
import hashlib
import json
from collections import Counter
from pathlib import Path


def digest(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(4*1024*1024), b''):
            h.update(block)
    return h.hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--directory', type=Path, default=Path('target/blue-flag-forward-settling'))
    args = parser.parse_args()
    directory = args.directory
    preflight = json.loads((directory/'preflight.json').read_text(encoding='utf-8-sig'))
    for entry in preflight['files']:
        assert digest(Path(entry['path'])) == entry['sha256'], f"Input drift: {entry['path']}"
    assert digest(directory/'source-before-run.patch') == preflight['tracked_diff_sha256']
    certificates = {}
    with (directory/'certificates.csv').open(newline='') as stream:
        for row in csv.DictReader(stream):
            assert row['id'] not in certificates
            certificates[row['id']] = row
    assert len(certificates) == preflight['profiles'] == 7392
    summaries = {}
    with (directory/'summary.csv').open(newline='') as stream:
        for row in csv.DictReader(stream):
            key = tuple(row[k] for k in ('v','rt','side','phase'))
            assert key not in summaries
            summaries[key] = row
    assert len(summaries) == 54
    tallies = {key:Counter() for key in summaries}
    group, rows, searches = [], 0, 0
    outcomes = Counter()
    with (directory/'raw.csv').open(newline='') as raw_stream, (directory/'searches.csv').open(newline='') as search_stream:
        search_rows = iter(csv.DictReader(search_stream))
        for row in csv.DictReader(raw_stream):
            assert None not in row, 'Malformed raw column count'
            key = tuple(row[k] for k in ('v','rt','side','phase'))
            count = tallies[key]
            count['total'] += 1
            cert = certificates[row['profile_id']]
            for field in ('ideal_nonreversal','rounded_nonreversal','rounded_range','algebra_pass','polynomial_pass'):
                expected = cert[field]
                actual = row[field]
                if expected in ('0','1'):
                    assert actual == ('true' if expected == '1' else 'false')
                else:
                    assert actual == expected
            assert row['scalar_interval_status'] == 'SCALAR_UNCERTIFIED'
            assert row['body_interval_status'] == 'BODY_UNCERTIFIED'
            assert row['full_certificate'] == 'false'
            assert row['reference_regularities'] == 'REFERENCE_C1_ONLY'
            assert int(row['sampled_points']) >= 1001
            for field in ('ideal_nonreversal','algebra_pass','sampled_screen_pass','polynomial_pass','ideal_plus_sampled_screen'):
                count[field] += row[field] == 'true'
            for field, metric, limit, below in [('center_fail','center_headroom',0,True),('yaw_box_fail','yaw_box_headroom',0,True),
                                               ('denom_fail','denominator_min',.5,True),('heading_fail','heading_max',.15,False),
                                               ('actual_fail','actual_ratio_max',1,False),('planner_fail','planner_ratio_max',1,False)]:
                value = float(row[metric])
                count[field] += value < limit if below else value > limit
            count['rounded_fail'] += row['rounded_nonreversal'] == 'FAIL'
            count['rounded_uncertified'] += row['rounded_nonreversal'] == 'UNCERTIFIED'
            count['proven_algebra_fail'] += row['proof_failure'] == 'true'
            count['scalar_uncertified'] += 1
            count['body_uncertified'] += 1
            assert all(abs(float(row[field])) < 1e-10 for field in ('r_y0','r_d0','r_e0','r_y1','r_d1','r_e1'))
            group.append(row)
            rows += 1
            if len(group) == 16:
                search = next(search_rows)
                group_key = tuple(row[k] for k in ('v','rt','side','phase','start_s'))
                assert all(tuple(x[k] for k in ('v','rt','side','phase','start_s')) == group_key for x in group)
                assert tuple(search[k] for k in ('v','rt','side','phase','start_s')) == group_key
                assert len(set((x['span'],x['end']) for x in group)) == 16
                proven = sum(x['proof_failure'] == 'true' for x in group)
                assert int(search['proven_algebra_fail']) == proven
                assert search['candidates'] == '16' and search['search_status'] == 'SEARCH_EXHAUSTED'
                assert search['outcome'] == ('ALL_PROVEN_FAIL' if proven == 16 else 'NO_CERTIFICATE')
                outcomes[search['outcome']] += 1
                group = []
                searches += 1
            if rows % 250000 == 0:
                print(f'verified raw rows {rows}',flush=True)
        assert next(search_rows,None) is None
    assert not group and rows == preflight['candidate_count'] == 2503008
    assert searches == 156438
    for key,count in tallies.items():
        assert count['total'] == 46352
        for field,value in count.items():
            assert int(summaries[key][field]) == value, (key,field,value,summaries[key][field])
        assert summaries[key]['certified_geometry'] == '0'
    totals = Counter()
    for count in tallies.values():
        totals.update(count)
    result = {'status':'PASS_EXHAUSTIVE_OBSERVATION_ACCOUNTING_ONLY','rows':rows,'searches':searches,
              'totals':dict(totals),'outcomes':dict(outcomes),'full_geometry_certificates':0,
              'files':[{'path':str(directory/name),'sha256':digest(directory/name)} for name in
                       ('raw.csv','summary.csv','searches.csv','profiles.csv','certificates.csv','roots.csv')]}
    print(json.dumps(result,indent=2),flush=True)
    (directory/'verification.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')


if __name__ == '__main__':
    main()
