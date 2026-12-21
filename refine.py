from pathlib import Path
root=Path('ue/Source/RaceSpectator')
p=root/'PitCrewPlayback.h'
s=p.read_text().replace('    void WriteReport', '''    double BodyLiftCm(int32 Car) const { return Car>=0 && Car<Cars ? BodyLift[Car] : 0.; }
    double HubLiftCm(int32 Car) const { return BodyLiftCm(Car)*(5./9.); }
    void WriteReport''').replace('Prop[6]','Prop[9]').replace('    uint8 WheelOffByCar', '    double BodyLift[Cars]={};\n    uint8 WheelOffByCar')
p.write_text(s)
p=root/'PitCrewPlayback.cpp'
s=p.read_text()
s=s.replace('constexpr double MaxWorkTime=20., SettleTime=.30;', '''constexpr double WorkRate=1.65, MaxWorkTime=20., SettleTime=.18;
    // These are presentation-key times only. All motion is sampled using
    // recorded Both-Frames-Parked time; nothing feeds back into physics.
    constexpr double LiftBegin=3.30, LiftTop=4.04, DropBegin=14.35, DropDone=15.05;
    constexpr double BodyTravelCm=9., HubTravelRatio=5./9.;''')
s=s.replace('''.Box(FVector(-36.,-15.,2.),FVector(38.,15.,8.));
            Shape.Box(FVector(-22.,-9.,8.),FVector(20.,9.,16.));
            Metal.Box(FVector(16.,-7.,15.),FVector(29.,7.,22.));
            for(const double X:{-28.,31.})
                for(const double Y:{-12.,12.})
                    Metal.Box(FVector(X-5.,Y-3.5,0.),FVector(X+5.,Y+3.5,8.));''','''.Ring(0.,7.,2.4,1.5,12);
            Metal.Ring(-6.,0.,2.9,1.6,12);''')
s=s.replace('''            Metal.Ring(0.,81.,2.2,1.55,12);
            Shape.Ring(70.,85.,3.45,2.0,12);
        }
        else
        {''','''            Shape.Ring(0.,81.,.92,.56,12);
        }
        else if(Type>=6)
        {
            // The model's local X is the cylinder axis. The component is
            // rotated nose-up to put its round foot on the pit pavement.
            Metal.Ring(0.,14.,2.45,1.75,12);
            Shape.Ring(0.,1.6,5.4,2.25,14);
            Shape.Ring(10.5,15.,3.2,2.0,12);
        }
        else
        {''')
s=s.replace('Type==2?FLinearColor(.34f,.035f,.019f):','Type==2?FLinearColor(.20f,.10f,.025f):').replace('Type>=4?FLinearColor(.19f,.10f,.025f)','Type>=4 && Type<6?FLinearColor(.19f,.10f,.025f)')
s=s.replace('const double Press=bJack ? FMath::Sin(Time*2.*UE_PI*1.32)*9. : FMath::Sin(Time*2.*UE_PI*3.)*2.6;','const double Press=bJack ? 0. : FMath::Sin(Time*2.*UE_PI*3.)*2.6;')
s=s.replace('WheelOffByCar[Car]=0;','WheelOffByCar[Car]=0; BodyLift[Car]=0.;').replace('<=MaxWorkTime*SimFrameHz','<=MaxWorkTime*SimFrameHz/WorkRate')
s=s.replace('const double Age=(Cursor-W->Start)/SimFrameHz;\n        if(Age<SettleTime', 'const double Elapsed=(Cursor-W->Start)/SimFrameHz;\n        const double Age=Elapsed*WorkRate;\n        if(Elapsed<SettleTime')
s=s.replace('Type<6;++Type) Crew.Prop','Type<9;++Type) Crew.Prop')
s=s.replace('''        const auto Hub=[&](int32 HubIndex){''','''        double RaisedHub=0.;
        const auto Hub=[&](int32 HubIndex){''').replace('SimCoords::ToUeLocation(B.Wheel[Car*4+HubIndex].position),Alpha);','SimCoords::ToUeLocation(B.Wheel[Car*4+HubIndex].position),Alpha)+FVector(0,0,RaisedHub);')
idx=s.index('        FVector Staged[3];')
s=s[:idx]+'''        if(!bOccupied)
        {
            const double Rise=MixStep(LiftBegin,LiftTop,Age)*(1.-MixStep(DropBegin,DropDone,Age));
            BodyLift[Car]=BodyTravelCm*Rise;
            RaisedHub=BodyLift[Car]*HubTravelRatio;
            if(Rise>.012)
            {
                for(int32 Leg=0;Leg<3;++Leg)
                {
                    const FVector Pad=Ground(Leg<2?129.:-134.,Leg==0?59.:Leg==1?-59.:0.);
                    if(auto* Foot=Crew.Prop[6+Leg].Get())
                    {
                        Foot->SetWorldTransform(FTransform(FRotator(90.,0.,0.),Pad,
                            FVector((10.+BodyTravelCm*Rise)/15.,1.,1.)));
                        Foot->SetVisibility(true);
                    }
                }
            }
        }
'''+s[idx:]
s=s.replace('''            const FVector Tool=bJack?Ground(267.,11.)+FVector(0,0,80.):''','''            // Representative external air fitting; no repeated floor-jack pumping.
            const FVector Coupler=Ground(243.,14.)+FVector(0,0,65.+BodyLift[Car]);
            const FVector Tool=bJack?Coupler:''')
s=s.replace('''            const double Crouch=MixStep(WorkStart-.16,WorkStart+.42,Age)*(1.-MixStep(Leave-.38,Leave+.16,Age))*
                (bJack?1.:(1.-MixStep(8.59,9.03,Age)*(1.-MixStep(10.03,10.47,Age))));
            auto P=Blend(Walk(At,Aim,Age,bWalk?.84:0.),Service(At,Tool,Age,bJack),Crouch);''','''            const double JackCrouch=MixStep(2.70,3.18,Age)*(1.-MixStep(3.45,4.25,Age))+
                MixStep(13.63,14.14,Age)*(1.-MixStep(14.65,15.40,Age));
            const double Crouch=bJack?JackCrouch:MixStep(WorkStart-.16,WorkStart+.42,Age)*
                (1.-MixStep(Leave-.38,Leave+.16,Age))*(1.-MixStep(8.59,9.03,Age)*(1.-MixStep(10.03,10.47,Age)));
            auto P=Blend(Walk(At,Aim,Age,bWalk?.98:0.),Service(At,Tool,Age,bJack),Crouch);
            if(bJack && Crouch>.02)
            {
                const FVector R=FVector::CrossProduct(FVector::UpVector,P.Forward);
                P.HandForward[1]=Flat(Coupler-P.Hand[1]);
                P.Elbow[1]=Bend(P.Shoulder[1],P.Hand[1],R-FVector::UpVector*.5,27.,27.);
            }''')
a=s.index('            if(bJack && Age>=2.62')
b=s.index('            if(!bJack && !bTight && !bHandling',a)
s=s[:a]+'''            if(bJack && Age>=2.74 && Age<15.25 && Crew.Prop[2].IsValid() && Crew.Prop[3].IsValid())
            {
                const bool bCoupled=Age>=LiftBegin && Age<DropBegin;
                const FVector Nozzle=bCoupled?Coupler:(P.Hand[1]+P.HandForward[1]*5.);
                const FVector Connection=Ground(360.,18.)+FVector(0,0,3.);
                const FVector Delta=Nozzle-Connection;
                Crew.Prop[2]->SetWorldLocationAndRotation(Nozzle,(-Along).Rotation());
                Crew.Prop[3]->SetWorldTransform(FTransform(FRotationMatrix::MakeFromX(Delta).ToQuat(),
                    Connection,FVector(Delta.Size()/81.,1.,1.)));
                Crew.Prop[2]->SetVisibility(true);
                Crew.Prop[3]->SetVisibility(true);
                ++JackSamples;
            }
'''+s[b:]
# Include precise quantities for smoke assertions. Iterate all pit slots even if camera not pinned.
s=s.replace('''        "jack_samples=%d\\ntire_samples=%d\\n"),''','''        "jack_samples=%d\\ntire_samples=%d\\nselected_body_lift_cm=%.3f\\nselected_hub_lift_cm=%.3f\\nselected_workers=%d\\n"),''')
s=s.replace('PoseHash,JackSamples,TireSamples),*Path);','PoseHash,JackSamples,TireSamples,BodyLiftCm(ProbeCar),HubLiftCm(ProbeCar),\n        ProbeCar>=0 && ProbeCar<Cars ? LastVisible[ProbeCar] : 0),*Path);')
p.write_text(s)
p=root/'RaceSpectatorGameMode.cpp'
s=p.read_text()
s=s.replace('const FVector Loc = FMath::Lerp(TA.GetLocation(), TB.GetLocation(), Alpha);','const FVector Loc = FMath::Lerp(TA.GetLocation(), TB.GetLocation(), Alpha)+\n            FVector(0,0,PitCrew.BodyLiftCm(C));',1)
s=s.replace('FMath::Lerp(HubA, HubB, Alpha),','FMath::Lerp(HubA, HubB, Alpha)+FVector(0,0,PitCrew.HubLiftCm(C)),',1)
p.write_text(s)
