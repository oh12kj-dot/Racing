    // Long upper fork and falling scoop of the 2025 ZR1 ZTK side intake.
    // At the A/B elevations its forward half and main throat must carry
    // the same silhouette; an isolated horizontal slot is not the part.
    struct FZrInductionSection { double X,Low,High; };
    inline static constexpr FZrInductionSection ZrIntakeRows[]={
        {-105.,.792,.792},{-101.,.755,.834},{-94.,.709,.835},
        {-85.,.652,.813},{-75.,.547,.784},{-67.,.422,.754},
        {-61.,.323,.732},{-55.,.237,.719},{-49.,.197,.710},
        {-44.,.252,.699},{-38.,.363,.692},{-30.,.509,.690},
        {-21.,.601,.683},{-12.,.654,.680},{-7.,.672,.672}};
    static FVector2D ZrIntakeBounds(double Q)
    {
        const BodyBuck::TStation<FZrInductionSection> S(ZrIntakeRows,UE_ARRAY_COUNT(ZrIntakeRows),Q);
        return FVector2D(S.Read(&FZrInductionSection::Low),S.Read(&FZrInductionSection::High));
    }
    void ZrInduction(double Side,const TArray<double>& Stations)
    {
        constexpr FColor LipCoat(37,41,45,215),ZrCavity(20,23,28,213),
            ZrScreen(41,44,48,165);
        const double Back=ZrIntakeRows[0].X;
        const double Fore=ZrIntakeRows[UE_ARRAY_COUNT(ZrIntakeRows)-1].X;
        const auto DuctPoint=[&](double Q,double T,double Depth){
            const auto E=ZrIntakeBounds(Q);
            const double R=FMath::Lerp(E.X,E.Y,T);
            return Skin(Q,Side,R)-Y*Side*Depth;
        };
        const auto Reach=[&](double Q){
            return Ease((Q-Back)/8.)*Ease((Fore-Q)/10.);
        };
        for(int32 Sect=1;Sect<Stations.Num();++Sect)
        {
            const double A=Stations[Sect-1],B=Stations[Sect];
            if(A<Back || B>Fore || B<=A) continue;
            // These are the exact landing vertices used by both sides of
            // Flanks, which avoids tiny light gaps at the scalloped lip.
            constexpr int32 Steps=2;
            for(bool Upper:{false,true})
            {
                M.Patch(6,Steps,[&](int32 J,int32 K){
                    const double T=(Upper==(Side>0.)?K:Steps-1-K)/double(Steps-1);
                    const double Q=FMath::Lerp(A,B,T);
                    const double C=J/5., R=Reach(Q);
                    const double F=Upper?1.-.14*C:.16*C;
                    return DuctPoint(Q,F,(.6*C+7.4*Sq(C))*R);
                },LipCoat);
            }
            M.Patch(10,Steps,[&](int32 J,int32 K){
                const double T=(Side>0.?K:Steps-1-K)/double(Steps-1);
                const double Q=FMath::Lerp(A,B,T);
                return DuctPoint(Q,FMath::Lerp(.16,.86,J/9.),8.*Reach(Q));
            },ZrCavity);
            // The swooping upper lip has a slim dividing blade. Its roots
            // start on the actual wall and dissolve inward at both tips.
            // Nothing projects beyond the surrounding painted side skin.
            M.Patch(5,Steps,[&](int32 J,int32 K){
                const double T=(Side>0.?K:Steps-1-K)/double(Steps-1);
                const double Q=FMath::Lerp(A,B,T), V=J/4.,R=Reach(Q);
                const double Cut=FMath::Lerp(1.,.745,.93*V);
                return DuctPoint(Q,Cut,(.16+3.78*V)*R);
            },LipCoat);
        }
        // Dark radiator bars face the true interior path and terminate
        // before its tapered ends. They cannot cross the rear wheel arch.
        for(int32 I=0;I<8;++I) for(int32 J=0;J<10;++J)
        {
            const double Q=-76.+I*4.01;
            const auto R=[&](int32 K){
                const double T=FMath::Lerp(.22,.655,K/10.);
                return DuctPoint(Q+T*2.41,T,6.1*Reach(Q));
            };
            M.Line(R(J),R(J+1),Y*Side,.235,ZrScreen);
        }
    }
