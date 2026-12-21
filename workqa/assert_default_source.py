"""Compare each default Rust source file to HEAD after removing diagnostic cfg items."""
from pathlib import Path
import subprocess,re
fs=('crates/sim-driver/src/driver.rs','crates/sim-driver/src/controller.rs',
    'crates/sim-driver/src/planner.rs','crates/sim-vehicle/src/vehicle.rs')
for file in fs:
 txt=Path(file).read_text(encoding='utf-8')
 # In the narrow patch each opt-in field/inline item/statement is single-line.
 # Only the gated getter has additional rustdoc; remove those lines too.
 feature=r'^ *#\[cfg\(feature = "road-native-diag"\)\]\n(?: *///[^\n]*\n)*[^\n]+\n(?:\n(?= *#\[cfg\(feature = "road-native-diag"\)\]| */// The Controller| */// 現在の状態))?'
 off,count=re.subn(feature,'',txt,flags=re.M)
 head=subprocess.check_output(['git','show',f'HEAD:{file}']).decode('utf-8').replace('\r\n','\n')
 assert off==head,(file,count)
 print(f'{file}: {count} optional items stripped; exact equality with HEAD')
