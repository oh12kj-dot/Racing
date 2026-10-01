"""Exact binary64 polynomial certificates for the preregistered test-only run.

Standard library only. Fraction arithmetic, square-free Sturm isolation, and
rational interval Horner bounds. No sampled extrema or epsilon sign passes.
"""
import argparse
import csv
import math
from fractions import Fraction as F
from pathlib import Path


def trim(p):
    p = list(p)
    while len(p) > 1 and p[-1] == 0:
        p.pop()
    return p


def value(p, x):
    result = F(0)
    for a in reversed(p):
        result = result * x + a
    return result


def derivative(p):
    return trim([i * a for i, a in enumerate(p)][1:] or [F(0)])


def divide(a, b):
    a, b = trim(a), trim(b)
    assert b != [0]
    q = [F(0)] * max(1, len(a) - len(b) + 1)
    while a != [0] and len(a) >= len(b):
        degree = len(a) - len(b)
        scale = a[-1] / b[-1]
        q[degree] += scale
        for i, x in enumerate(b):
            a[i + degree] -= scale * x
        a = trim(a)
    return trim(q), a


def gcd(a, b):
    while b != [0]:
        a, b = b, divide(a, b)[1]
    return [x / a[-1] for x in a]


def roots(p):
    """Disjoint rational enclosures of every distinct root on [0,1].

    Repeated roots are retained via exact square-free factorization. Brackets
    containing one root have width <=2^-48; all root counts are exact.
    """
    p = trim(p)
    if len(p) <= 1:
        return []
    p, remainder = divide(p, gcd(p, derivative(p)))
    assert remainder == [0]
    found = []
    for x in (F(0), F(1)):
        if value(p, x) == 0:
            found.append((x, x))
            p, remainder = divide(p, [-x, F(1)])
            assert remainder == [0]
    if len(p) <= 1:
        return sorted(found)
    endpoints = list(found)
    sequence = [p, derivative(p)]
    while sequence[-1] != [0]:
        r = divide(sequence[-2], sequence[-1])[1]
        if r == [0]:
            break
        # Positive rescaling bounds integer growth while preserving signs.
        scale = abs(r[-1])
        sequence.append([-x / scale for x in r])

    def variations(x):
        signs = [1 if z > 0 else -1 for a in sequence if (z := value(a, x)) != 0]
        return sum(a != b for a, b in zip(signs, signs[1:]))

    pending = [(F(0), F(1), variations(F(0)) - variations(F(1)))]
    while pending:
        lo, hi, count = pending.pop()
        if count == 0:
            continue
        mid = (lo + hi) / 2
        if value(p, mid) == 0:
            # Rebuild after exact deflation to avoid endpoint conventions at
            # dyadic roots, including the common midpoint stationary root.
            deflated, rem = divide(p, [-mid, F(1)])
            assert rem == [0]
            # Global restart already isolates all earlier interior roots again.
            # Retain only the endpoint roots stripped from this polynomial.
            return sorted(endpoints + [(mid, mid)] + roots(deflated))
        if count == 1 and hi - lo <= F(1, 2**48):
            found.append((lo, hi))
            continue
        left_count = variations(lo) - variations(mid)
        pending.append((mid, hi, count - left_count))
        pending.append((lo, mid, left_count))
    return sorted(found)


def mul(a, b):
    products = [x * y for x in a for y in b]
    return min(products), max(products)


def enclosure(p, interval):
    result = (F(0), F(0))
    for coefficient in reversed(p):
        result = mul(result, interval)
        result = result[0] + coefficient, result[1] + coefficient
    return result


def extrema(p):
    critical = roots(derivative(p))
    bounds = [enclosure(p, point) for point in [(F(0), F(0)), (F(1), F(1))] + critical]
    return min(x[0] for x in bounds), max(x[1] for x in bounds), critical


def outward(x, upper=False):
    rounded = float(x)
    exact = F(rounded)
    if (upper and exact < x) or (not upper and exact > x):
        rounded = math.nextafter(rounded, math.inf if upper else -math.inf)
    return format(rounded, '.17e')


def quadratic_nonnegative(p):
    p = list(p) + [F(0)] * (3 - len(p))
    checks = [value(p, F(0)), value(p, F(1))]
    if p[2] > 0:
        vertex = -p[1] / (2 * p[2])
        if 0 < vertex < 1:
            checks.append(value(p, vertex))
    return min(checks) >= 0


def certify(row):
    y, d, e, end, span, side = [F(float(row[k])) for k in ('y', 'd', 'e', 'end', 'span', 'side')]
    rounded = [F(float(row[f'a{i}'])) for i in range(6)]
    b, c, a = span * d, span * span * e / 2, end - y
    ideal = [y, b, c, 10*a-6*b-3*c, -15*a+8*b+3*c, 6*a-3*b-c]
    assert value(ideal, F(0)) == y and value(ideal, F(1)) == end
    assert value(derivative(ideal), F(0))/span == d
    assert value(derivative(derivative(ideal)), F(0))/span**2 == e
    assert value(derivative(ideal), F(1)) == 0
    assert value(derivative(derivative(ideal)), F(1)) == 0
    ideal_pass = side*d > 0 and quadratic_nonnegative([side*b, side*(2*b+2*c), side*(30*a-15*b-5*c)])
    ideal_bounds, actual_bounds, critical = [], [], []
    ip, ap = ideal, rounded
    for order in range(3):
        il, ih, _ = extrema(ip)
        al, ah, rr = extrema(ap)
        divisor = span**order
        ideal_bounds.extend((il/divisor, ih/divisor))
        actual_bounds.extend((al/divisor, ah/divisor))
        critical.extend(rr)
        ip, ap = derivative(ip), derivative(ap)
    signed_slope_min = actual_bounds[2] if side > 0 else -actual_bounds[3]
    rounded_sign = 'PASS' if signed_slope_min >= 0 else 'UNCERTIFIED'
    # An exact negative endpoint is a proven coefficient-rounding reversal.
    signed_endpoint = side*value(derivative(rounded), F(1))/span
    if signed_endpoint < 0:
        rounded_sign = 'FAIL'
    # Range disagreement is recorded; never reinterpret an epsilon as clearance.
    range_ok = actual_bounds[0] >= min(y,end) and actual_bounds[1] <= max(y,end)
    polynomial_pass = ideal_pass and rounded_sign == 'PASS' and range_ok
    # Enclose binary64 evaluation error separately from coefficient rounding.
    # eval uses <=128 elementary operations (including powers <=5 and physical
    # scaling). No overflow is allowed; 128 minimum subnormal contributions
    # cover gradual underflow. This conservative uniform bound does not get an
    # epsilon sign pass at a structural zero derivative.
    epsilon = F(1, 2**53)
    gamma = 128*epsilon/(1-128*epsilon)
    tiny = F(math.ulp(0.0))
    eval_errors = []
    pp = rounded
    for order in range(3):
        scale = span**order
        eval_errors.append(gamma*sum(abs(x) for x in pp)/scale + 128*tiny*(1+1/scale))
        pp = derivative(pp)
    signed_lower = signed_slope_min-eval_errors[1]
    eval_range = actual_bounds[0]-eval_errors[0] >= min(y,end) and actual_bounds[1]+eval_errors[0] <= max(y,end)
    passed = polynomial_pass and signed_lower >= 0 and eval_range
    fields = [row['id'], str(int(ideal_pass)), rounded_sign, str(int(range_ok)), str(int(passed))]
    for bounds in (ideal_bounds, actual_bounds):
        fields.extend(outward(x, i % 2 == 1) for i,x in enumerate(bounds))
    # Both isolating interval endpoints are used in point diagnostics; their
    # exact intervals remain separately in roots.csv and prove root accounting.
    samples = sorted(set(float(x) for interval in critical for x in interval))
    fields.append(';'.join(format(x, '.17e') for x in samples))
    fields.append(outward(max(abs(x-z) for x,z in zip(ideal,rounded)), True))
    fields.extend(outward(x,True) for x in eval_errors)
    fields.append(str(int(polynomial_pass)))
    return fields, critical


def self_test():
    assert quadratic_nonnegative([F(1),F(-2),F(1)])
    assert not quadratic_nonnegative([F(3,16),F(-1),F(1)])
    assert roots([F(1,4),F(-1),F(1)]) == [(F(1,2),F(1,2))]
    assert roots([F(0)]) == []
    assert roots([F(0),F(0),F(1)]) == [(F(0),F(0))]
    assert roots([F(0),F(-1),F(1)]) == [(F(0),F(0)),(F(1),F(1))]
    rr = roots([F(3,32),F(-1,8),F(-3,4),F(1)])
    assert len(rr) == 2 and rr[0][1] < rr[1][0]
    assert rr[1] == (F(3,4),F(3,4))
    rr = roots([F(-1,2),F(0),F(1)])
    assert len(rr) == 1 and rr[0][0]**2 <= F(1,2) <= rr[0][1]**2
    for side in (-1,1):
        row = dict(id='0',y=str(side),d=str(side/8),e='0',end=str(2*side),span='1',side=str(side))
        coeff = [side,side/8,0,10*side-6*side/8,-15*side+8*side/8,6*side-3*side/8]
        row.update({f'a{i}':str(x) for i,x in enumerate(coeff)})
        fields, _ = certify(row)
        assert fields[1:4] == ['1','PASS','1'] and fields[-1] == '1'
        assert fields[4] == '0'  # conservative evaluation enclosure at zero
    assert F(outward(F(1,3))) <= F(1,3) <= F(outward(F(1,3),True))
    print('exact algebra synthetic checks PASS', flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--directory', type=Path)
    args = parser.parse_args()
    self_test()
    if args.directory is None:
        return
    directory = args.directory
    with (directory/'profiles.csv').open(newline='') as source, (directory/'certificates.csv').open('w',newline='') as sink, (directory/'roots.csv').open('w',newline='') as root_sink:
        writer, root_writer = csv.writer(sink,lineterminator='\n'), csv.writer(root_sink,lineterminator='\n')
        writer.writerow(['id','ideal_nonreversal','rounded_nonreversal','rounded_range','algebra_pass']+[f'{kind}_{metric}_{bound}' for kind in ('ideal','rounded') for metric in ('q','d','dd') for bound in ('lo','hi')]+['critical_u','coefficient_rounding_max','eval_error_q','eval_error_d','eval_error_dd','polynomial_pass'])
        root_writer.writerow(['id','root_index','lo_numerator','lo_denominator','hi_numerator','hi_denominator'])
        for count,row in enumerate(csv.DictReader(source),1):
            fields, brackets = certify(row)
            writer.writerow(fields)
            for i,(lo,hi) in enumerate(brackets):
                root_writer.writerow([row['id'],i,lo.numerator,lo.denominator,hi.numerator,hi.denominator])
            if count % 256 == 0:
                print(f'exact profiles {count}',flush=True)
    print(f'exact profiles complete: {count}',flush=True)


if __name__ == '__main__':
    main()
