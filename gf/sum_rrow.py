import re, sys, collections
path = sys.argv[1]
pat = re.compile(r"RROW (\S+) .*?ahead (\w+) contacts (\d+) beyond_f ([\d.]+) beyond_l ([\d.]+) setups (\d+) go (\d+) nogo (\d+) giveup (\d+)")
agg = collections.defaultdict(lambda: dict(runs=0,passes=0,contacts=0,exc=0,setups=0,go=0,nogo=0,giveup=0, hp_nogo_contact=0))
for line in open(path, encoding="utf-8", errors="ignore"):
    m = pat.search(line)
    if not m: continue
    corner, ahead, contacts, bf, bl, setups, go, nogo, gu = m.groups()
    for key in ("all", corner):
        a = agg[key]; a["runs"]+=1
        a["passes"] += ahead=="true"; a["contacts"]+=int(contacts)
        a["exc"] += float(bf)>1.0 or float(bl)>1.0
        a["setups"]+=int(setups); a["go"]+=int(go); a["nogo"]+=int(nogo); a["giveup"]+=int(gu)
        if corner=="hairpin" and int(nogo)>0 and int(contacts)>0: a["hp_nogo_contact"]+=1
        if corner=="hairpin" and (int(nogo)>0 or int(gu)>0) and int(contacts)>0: a["hp_nogo_gu_contact"]=a.get("hp_nogo_gu_contact",0)+1
for k in ("all","T2","T3","hairpin"):
    print(k, agg[k])
