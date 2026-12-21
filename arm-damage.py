
from pathlib import Path
def E(name, a, b):
 p=Path('ue/Source/RaceSpectator')/name
 s=p.read_text(encoding='utf-8')
 assert a in s
 p.write_text(s.replace(a,b,1),encoding='utf-8')
E('SimWorker.h','\tbool bStopAtFieldFinish = false;','''    int32 (*EnableContactDamage)(SimRace*,uint32)=nullptr;
    bool bStopAtFieldFinish = false;''')
E('SimWorker.cpp','    if (!Inputs.VenueJson.empty())','''    if (Inputs.EnableContactDamage)
    {
        const int32 DamageRc=Inputs.EnableContactDamage(Race,1);
        if (DamageRc!=SIM_OK)
        {
            SetError(TEXT("sim_race_enable_contact_consequence"),DamageRc);
            sim_race_destroy(Race);
            return 1;
        }
    }
    if (!Inputs.VenueJson.empty())''')
E('RaceSpectatorGameMode.cpp','    Inputs.bStopAtFieldFinish = (RunSeconds <= 0.0 && !bScripted) ||','''    if (Preset==SIM_PRESET_APP && (Mixed==2 || Mixed==3) &&
        !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoContactDamage")))
        Inputs.EnableContactDamage=reinterpret_cast<decltype(Inputs.EnableContactDamage)>(
            FPlatformProcess::GetDllExport(FfiDllHandle,TEXT("sim_race_enable_contact_consequence")));
    Inputs.bStopAtFieldFinish = (RunSeconds <= 0.0 && !bScripted) ||''')

