    // Factory 6MT leather gaiter and mounted surround. The existing
    // moving knob keeps its original rig point and gear-change motion.
    void CamaroManualGaiter(FVector Knob)
    {
        constexpr int32 Count=64;
        constexpr FColor CamGateEdge(104,109,117,150),
            CamGateInner(48,51,57,173),CamLeather(30,32,37,205),
            CamStitch(108,33,43,172);
        const auto Base=[&](double A,double Scale,double Lift){
            const double C=FMesh::Round(FMath::Cos(A),.66),S=FMesh::Round(FMath::Sin(A),.55);
            const double X0=Knob.X-1.05+8.64*C*Scale;
            const double Y0=Knob.Y+S*(6.63-.51*C)*Scale;
            return FVector(X0,Y0,Knob.Z-7.80+.243*(X0+3.5)+Lift);
        };
        M.Patch(5,Count,[&](int32 J,int32 K){
            constexpr double Sc[]={1.,.985,.946,.895,.869};
            constexpr double Zf[]={-.41,.147,.249,.123,-.233};
            return Base(-2.*PI*K/Count,Sc[J],Zf[J]);
        },CamGateEdge,true);
        M.Patch(3,Count,[&](int32 J,int32 K){
            return Base(-2.*PI*K/Count,FMath::Lerp(.869,.844,J*.5),FMath::Lerp(-.233,-.381,J*.5));
        },CamGateInner,true);
        const auto Cloth=[&](double T,double A){
            const double V=Ease(T);
            const auto Seat=Base(A,.844,-.381);
            const double Sg=.5+.5*FMath::Sin(3.*A+.11),
                Twill=.59*FMath::Sin(5.*A+.92)+.42*FMath::Cos(8.*A-.14);
            const auto Collar=Knob+FVector(.61+2.03*FMath::Cos(A),2.00*FMath::Sin(A),-4.65);
            auto P=FMath::Lerp(Seat,Collar,V);
            const double Fold=.86*FMath::Sin(PI*T)*Twill*(.73+.27*Sg);
            P+=FVector(-.43*Fold*FMath::Cos(A),-.46*Fold*FMath::Sin(A),Fold);
            return P;
        };
        M.Patch(18,Count,[&](int32 J,int32 K){
            return Cloth(J/17.,-2.*PI*K/Count);
        },CamLeather,true);
        M.Patch(5,Count,[&](int32 J,int32 K){
            const double A=-2.*PI*K/Count,T=J/4.;
            return Cloth(1.,A)+FVector(-.369*T*FMath::Cos(A),-.350*T*FMath::Sin(A),-.74*T);
        },CamGateInner,true);
        for(double A:{-.425,.425})
        {
            for(int32 J=0;J<9;++J)
            {
                const auto P=[&](double T){return Cloth(T,A)+Z*.063;};
                const double T=.39+.052*J;
                M.Line(P(T),P(T+.025),Z,.119,CamStitch);
            }
        }
    }
