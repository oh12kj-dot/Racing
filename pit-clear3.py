from pathlib import Path
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.cpp")
s=p.read_text(encoding="utf8")
def r(a,b):
 global s
 assert s.count(a)==1, a
 s=s.replace(a,b)
r("            else // straight stop mark and bright approach tabs","""            else if(Type==16)
            {
                // Anchored to the garage side; span crosses over the bay with
                // no post in either driving path. Hang the optical unit below.
                Shape.Box({-10.,-9.,0.},{9.,9.,258.});
                Shape.Box({5.,-6.,245.},{321.,6.,258.});
                Shape.Box({307.,-5.,208.},{318.,5.,251.});
                Metal.Box({-19.,-18.,0.},{22.,18.,4.});
            }
            else // straight stop mark and bright approach tabs""")
r("for(int32 K=16;K<19;++K) Crew.Prop[K]=BuildProp(Actor,Mat,K-6);","""for(int32 K=16;K<19;++K) Crew.Prop[K]=BuildProp(Actor,Mat,K-6);
                Crew.Prop[19]=BuildProp(Actor,Mat,16);""")
r("            Place(16,Gantry,-Along);","""            Place(19,Geometry->ToUe(BoxS+3.20,BoxT+3.12),-Left);
            Place(16,Gantry,-Along);""")
r("    for(auto& W:ProbeWorkers) W.bShown=false;","""    for(auto& W:ProbeWorkers) W.bShown=false;
    SelectedGearCue=0; SelectedCuePhase=INDEX_NONE; SelectedCrewRoute=1.; SelectedController=false;""")
r("        const bool bSignalGreen=bReleased && (Since<0. || Since<.90);","""        const bool bSignalGreen=bReleased && (Since<0. || Since<.90);
        if(Car==ProbeCar)
        {
            SelectedGearCue=bSignalGreen ? 2 : Since<0. ? 1 : 0;
            SelectedCuePhase=int32(T.pit_phase);
            SelectedCrewRoute=Staging;
        }""")
r("                ++ControllerSamples;","""                ++ControllerSamples;
                if(Car==ProbeCar) SelectedController=true;""")
r("    Report+=FString::Printf(TEXT(\"crew_red_samples=", """    Report+=FString::Printf(TEXT("selected_cue=%d\\nselected_pit_phase=%d\\nselected_crew_route=%.6f\\nselected_controller=%d\\n"),
        SelectedGearCue,SelectedCuePhase,SelectedCrewRoute,int32(SelectedController));
    Report+=FString::Printf(TEXT("crew_red_samples=""")
s=s.replace("\"selected_cue=%d"+chr(10)+"selected_pit_phase=%d","\"selected_cue=%d\\nselected_pit_phase=%d")
p.write_text(s,encoding="utf8")
p=Path("ue/Source/RaceSpectator/PitCrewPlayback.h")
s=p.read_text(encoding="utf8").replace("Prop[19]","Prop[20]").replace("    int32 GreenCueSamples=","""    int32 SelectedGearCue=0,SelectedCuePhase=INDEX_NONE;
    double SelectedCrewRoute=1.;
    bool SelectedController=false;
    int32 GreenCueSamples=""")
p.write_text(s,encoding="utf8")
