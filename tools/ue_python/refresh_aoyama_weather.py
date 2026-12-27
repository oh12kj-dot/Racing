"""Apply shared weather settings to the existing shipping maps without rebuilding the scene."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
import json
import os
import sys
from pathlib import Path
import unreal as u

sys.path.insert(0,str(Path(__file__).resolve().parent))
from aoyama_environment import tune_atmosphere, tune_cloud, tune_sun

level=u.get_editor_subsystem(u.LevelEditorSubsystem)
actors=u.get_editor_subsystem(u.EditorActorSubsystem)
report={}
for lv in ("L_Expanded","L_Spike"):
    assert level.load_level("/Game/Spike/Maps/"+lv), lv
    jobs={u.DirectionalLight:tune_sun,u.SkyAtmosphere:tune_atmosphere,u.VolumetricCloud:tune_cloud}
    counts={c.__name__:0 for c in jobs}
    for actor in actors.get_all_level_actors():
        for cls, func in jobs.items():
            if isinstance(actor, cls):
                func(u,actor)
                counts[cls.__name__]+=1
    assert all(n==1 for n in counts.values()), (lv,counts)
    assert level.save_current_level(), lv
    report[lv]=counts
Path(os.environ["RACE_WEATHER_REPORT"]).write_text(json.dumps({"ok":True,"maps":report},indent=2))
