"""Emit a review-only patch for the inward crawl candidate; never apply automatically."""
from pathlib import Path
import subprocess
import difflib
p=Path(__file__).resolve().parent
files=['crates/sim-driver/src/rejoin.rs','crates/sim-driver/src/driver.rs']
changes=[]
for f in files:
 original=subprocess.check_output(['git','show','f352180b:'+f],cwd=p).decode('utf8')
 new=(p/f).read_text(encoding='utf8')
 if f.endswith('rejoin.rs'):
  mark='        // Bearing of the aim'
  delimit='        if bearing.abs()'
  i,j=(new.index(x) for x in (mark,delimit))
  i0,j0=(original.index(x) for x in (mark,delimit))
  new=new[:i]+original[i0:j0]+new[j:]
  i=new.index('    #[test]\n    fn near_hairpin_rejoin_bearing_can_be_opposite_the_flat_shortcut')
  j=new.index('    fn self_at(',i)
  new=new[:i]+new[j:]
  i=new.index('        static CRAWL_TRIAL')
  j=new.index('        let inward =',i)
  new=new[:i]+new[j:]
  new=new.replace('if trial != 0 && i.track.name()=="Aoyama Ring" && drive==Drive::Crawl {',
                  'if i.track.name() == "Aoyama Ring" && drive == Drive::Crawl {')
  new=new.replace('!nearby && (trial == 1 || inward)', '!nearby && inward')
  new=''.join(line for line in new.splitlines(keepends=True) if 'eprintln!("crawl aid' not in line)
 changes.extend(difflib.unified_diff(original.splitlines(keepends=True),new.splitlines(keepends=True),
                                      fromfile='a/'+f,tofile='b/'+f))
(p/'inward-promotion-review.patch').write_text(''.join(changes),encoding='utf8',newline='\n')
