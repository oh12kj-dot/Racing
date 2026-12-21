import csv, pathlib, sys
p=pathlib.Path(__file__).resolve().parent
r=p.parent/'race-dynamics-review-20261212'
with (r/'inward-1.csv').open("rb") as a,(p/'promotion-1.csv').open("rb") as b,(r/'stock-1.csv').open("rb") as c:
    match=0
    first=None
    sample=None
    for previous,line,stock in zip(a,b,c):
        assert previous==line,(match,previous,line)
        if line!=stock and first is None:first=(match,line.decode().split(",")[:8])
        if line.startswith(b"21600,") and b",11," in line: sample=line.decode().strip()
        match+=1
    assert not b.read(1),"unexpected additional output in clean binary"
    assert match>165000 and first and first[0]>140000
print(f"Identical with inward experiment from startup through recovery; {match} matched lines.")
print("First difference from stock",first)
