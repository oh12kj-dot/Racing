"""Fore-aft placement of the M4 GT3 EVO's rear face. Pure Python: the audits import it.

Each entry is the measured station minus the loft's own, in centimetres
(docs/car-references/gt3/measurements/ridge/notes.md).
"""

# Shift of the loft's rear face above the split: rows by height, columns by Y.
SHIFT_Y = (0, 10, 20, 30, 40, 50, 60, 70, 77, 82, 86, 89, 92, 96, 101)
SHIFT = ((60, (11.7, 10.6, 8.8, 6.5, 3.9, .2, -2.7, -6.3, -8.4, -9.4, -9.6, -4.2, 0, 0, 0)),
         (64, (11.7, 10.6, 8.8, 6.5, 3.9, .2, -2.7, -6.3, -8.4, -9.4, -9.6, -4.2, 0, 0, 0)),
         (68, (10.8, 9.7, 8.0, 5.8, 3.1, -.6, -3.6, -4.8, -5., -4.7, -4., -1.6, 0, 0, 0)),
         (72, (10.5, 9.4, 7.6, 5.5, 3.0, 0, -2., -2., -1.2, -.5, 0, 0, 0, 0, 0)),
         (76, (9.7, 8.7, 7.0, 5.4, 3.2, .5, -.6, 0, 0, 0, 0, 0, 0, 0, 0)),
         (80, (9.9, 8.9, 7.3, 5.5, 3.5, 1.3, 0, 0, 0, 0, 0, 0, 0, 0, 0)),
         (84, (6.6, 5.9, 5.0, 3.9, 2.5, .8, 0, 0, 0, 0, 0, 0, 0, 0, 0)),
         (88, (2.2, 2.0, 1.7, 1.3, .8, .3, 0, 0, 0, 0, 0, 0, 0, 0, 0)),
         (90.2, (0,)*15))


def hermite(knots, values, t):
    """Cubic through the knots without overshoot beyond the neighbouring values."""
    if t <= knots[0]:
        return values[0]
    if t >= knots[-1]:
        return values[-1]
    i = max(k for k in range(len(knots)-1) if knots[k] <= t)
    d = [(values[k+1]-values[k])/(knots[k+1]-knots[k]) for k in range(len(knots)-1)]

    def slope(k):
        if k in (0, len(knots)-1):
            return 0.
        a, b = d[k-1], d[k]
        return 2.*a*b/(a+b) if a*b > 0. else 0.
    h = knots[i+1]-knots[i]
    s = (t-knots[i])/h
    return ((2*s**3-3*s*s+1)*values[i] + (s**3-2*s*s+s)*h*slope(i)
            + (3*s*s-2*s**3)*values[i+1] + (s**3-s*s)*h*slope(i+1))


def shift(x, y, z):
    """Fore-aft correction [m] of a loft point (metres), rear face only."""
    ahead = max(0., min(1., (-x-1.93)/.22))
    if not ahead or y < .55 or y > .902:
        return 0.
    a = abs(z)*100.
    row = [hermite(SHIFT_Y, r, a) for _, r in SHIFT]
    return .01*ahead*ahead*(3.-2.*ahead)*hermite([h for h, _ in SHIFT], row, y*100.)
