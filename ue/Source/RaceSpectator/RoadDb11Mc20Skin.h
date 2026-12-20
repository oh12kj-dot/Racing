#pragma once
namespace EuroRoad
{
    inline FSpan CutAt(FOpening A,double K,double Bottom,double Top)
    {
        const double First=A.Rows[0].X,Last=A.Rows[A.Count-1].X;
        const auto B=Bounds(A,FMath::Clamp(K,First,Last));
        const double C=FMath::Clamp((B.Low+B.High)*.5,Bottom,Top);
        if(K<First || K>Last) return {C,C};
        return {FMath::Clamp(B.Low,Bottom,Top),FMath::Clamp(B.High,Bottom,Top)};
    }
    template<class At> inline void Strip(FMesh& M,double A,double B,int32 Rows,int32 Cols,bool Flip,At Point,FColor Color)
    {
        M.Patch(Rows,Cols,[&](int J,int K){
            const double U=(Flip?Rows-1-J:J)/double(Rows-1);
            return Point(FMath::Lerp(A,B,U),K/double(Cols-1));
        },Color);
    }
    // Vertical interval cuts, not color-filled proxy holes. Split along each
    // exact endpoint so the machined lip and skin share the same curve.
    template<class At> inline void WithCuts(FMesh& M,double A,double B,
        FOpening LowerHole,FOpening UpperHole,bool Flip,At Point,FColor Color,int Density,
        bool HasLower=true,bool HasUpper=true)
    {
        TArray<double> Breaks{A,B};
        for(const auto OpeningToCut:{LowerHole,UpperHole})
            for(int I=0;I<OpeningToCut.Count;++I)
            {
                const double S=OpeningToCut.Rows[I].X;
                if(S>A && S<B) Breaks.AddUnique(S);
            }
        Breaks.Sort();
        for(int I=1;I<Breaks.Num();++I)
        {
            const double L=Breaks[I-1],R=Breaks[I];
            const int32 Rows=FMath::Max(2,1+FMath::CeilToInt(Density*(R-L)/(B-A)));
            const auto Active=[&](FOpening H){return (L+R)*.5>H.Rows[0].X&&(L+R)*.5<H.Rows[H.Count-1].X;};
            const bool Lo=HasLower&&Active(LowerHole), Hi=HasUpper&&Active(UpperHole);
            for(int Band=0;Band<1+int(Lo)+int(Hi);++Band)
            {
                Strip(M,L,R,Rows,13,Flip,[&](double S,double T){
                    const auto Low=Lo?CutAt(LowerHole,S,0.,1.):FSpan{0.,0.};
                    const auto High=Hi?CutAt(UpperHole,S,0.,1.):FSpan{1.,1.};
                    const double Bot=Band==0?0.:Band==1&&Lo?Low.High:High.High;
                    const double Top=Band==0?(Lo?Low.Low:High.Low):Band==1&&Lo?High.Low:1.;
                    return Point(S,FMath::Lerp(Bot,Top,T));
                },Color);
            }
        }
    }
    struct FSkin
    {
        bool Mc;
        const HeroRoad::FStation* SideRows;
        const HeroRoad::FCanopy* RoofRows;
        int32 N,NR;
        double Front,Rear,Axle,FrontEdge,RearEdge;
        FSkin(bool In):Mc(In),SideRows(In?McSide:DbSide),RoofRows(In?McRoof:DbRoof),
            N(In?UE_ARRAY_COUNT(McSide):UE_ARRAY_COUNT(DbSide)),NR(In?UE_ARRAY_COUNT(McRoof):UE_ARRAY_COUNT(DbRoof)),
            Front(SideRows[N-1].X),Rear(SideRows[0].X),Axle(In?135.:140.25),
            FrontEdge(RoofRows[NR-1].X),RearEdge(RoofRows[0].X){}
        HeroRoad::FStation Station(double Q) const
        {
            const BodyBuck::TStation<HeroRoad::FStation> At(SideRows,N,Q);
            using S=HeroRoad::FStation;
            return {Q,At.Read(&S::W),At.Read(&S::Sill),At.Read(&S::Belt),At.Read(&S::Mid)};
        }
        double TireR(bool IsFront) const { return Mc?(IsFront?33.975:34.55):(IsFront?35.60:35.725); }
        double Arch(double Q,double Base) const
        {
            const bool IsFront=Q>=0.;
            const double R=TireR(IsFront)+1.1;
            const double CZ=TireR(IsFront);
            const double D=FMath::Abs(Q-(IsFront?Axle:-Axle));
            const double Top=CZ+FMath::Sqrt(FMath::Max(0.,Sq(R+2.65)-Sq(D)));
            return FMath::Lerp(Base,Top,Ease((R+2.65-D)/3.8));
        }
        FVector Point(double Q,double U,double V) const
        {
            // One die roll for the three body patches. Near a shared seam
            // toroidal tangents keep the light from abruptly changing as
            // the same surface bends around the bonnet or rear shoulder.
            auto Die=Mc?FPress{24.8,21.9,.208,.146,.188}:FPress{25.5,20.2,.244,.142,.173};
            if(Q<0.)
            {
                // Rear photos (MC20 x3, DB11 x2, 2026-12-20): the deck ends
                // in a crisp transverse lip over a near-vertical tail face.
                // Only the upper rear edge is sharpened; the lower return,
                // the plan-view corner roll and the front end are unchanged.
                Die.Rear=FMath::Lerp(Die.Rear,Mc?4.5:5.5,Ease((V-.50)/.35));
                Die.Crown=FMath::Lerp(Die.Crown,Mc?.05:.06,Ease((Rear+45.-Q)/30.));
            }
            // The rocker uses a folded lower seam. A wheel opening is a cut
            // through that seam, not a turn of the exterior skin down inside
            // the wheel. Rounding U *before* ArchLift (|U|^12) can displace
            // the near painted edge below the spokes, in front of the liner.
            const double WheelD=FMath::Abs(FMath::Abs(Q)-Axle);
            const double ArchRadius=TireR(Q>=0.)+3.75;
            const double LowerReturn=Mc?.066*Ease((WheelD-ArchRadius)/7.):.066;
            RollEdge(Q>=0.?Front:-Rear,Die,LowerReturn,Q,U,V);
            const auto S=Station(Q);
            const double A=FMath::Abs(U);
            const bool Nose=Q>=0.;
            const double End=Ease((Nose?Q-(Front-43.):(Rear+42.)-Q)/(Nose?43.:42.));
            const double Middle=Bell((Q+(Mc?13.:23.))/93.);
            const double Shoulder=Bell((V-.76)/.20);
            const double Width=S.W-1.07*Sq((V-.60))-
                (Mc?5.8:3.9)*Middle*Bell((V-.31)/.24)+
                (Mc?1.57:1.45)*Middle*Bell((V-.065)/.092)+
                (Mc?1.54:.98)*Middle*Shoulder;
            const double ArchLift=(Arch(Q,S.Sill)-S.Sill)*FMath::Pow(A,12.);
            const double DeckZ=FMath::Lerp(S.Mid,S.Belt,Sq(A))+
                (Mc?1.94:1.42)*Bell((A-.824)/.12)*Bell((Q-(Mc?149.:123.))/66.)+
                (Mc?.76:1.66)*Bell((A-.577)/.102)*Bell((Q-114.)/62.)-
                (Mc?1.21:.94)*Bell((A-(Mc?.451:.509))/.096)*
                    Ease((Q-(Mc?85.:89.))/16.)*Ease(((Mc?216.:222.)-Q)/21.)-
                (Mc?3.72:3.07)*Bell((A-.774)/.163)*
                    Ease((Q-173.)/42.)*Ease(((Mc?232.:245.)-Q)/11.)+
                (Mc?1.12:1.35)*Bell((A-.886)/.107)*Bell((Q-156.)/30.);
            const double Roller=End*(Nose?14.9:12.0)*FMath::Pow(A,2.8)*(Nose?.73+.27*V:.92);
            const double EndCrown=End*(Nose?1.09:.45)*FMath::Sin(PI*V)*(1.-Sq(A));
            const double LowerTuck=End*(Nose?2.8:3.8)*(1.-V)*A*A;
            return {Q+(Nose?-1.:1.)*(Roller+LowerTuck-EndCrown),
                    U*(Width-End*2.25*Sq(A)*Sq(1.-V)),
                    FMath::Lerp(S.Sill+ArchLift,DeckZ,V)};
        }
        FVector Roof(double Q,double U) const
        {
            using C=HeroRoad::FCanopy;
            const BodyBuck::TStation<C> At(RoofRows,NR,Q);
            const double Foot=At.Read(&C::Foot), H=At.Read(&C::Height);
            // DB11's narrow rear rail opens into a strongly splayed, deep
            // flying buttress. Shape the blade instead of painting over
            // the too-wide side glazing. No shift at the lower deck bond
            // or the forward windscreen points.
            const double DbRearDraw=Mc?0.:Bell((Q+96.)/39.8)*Ease((-Q-20.)/36.);
            const double Top=At.Read(&C::Top)-12.20*DbRearDraw;
            const double A=FMath::Abs(U), Side=U<0.?-1.:1.;
            const double Crown=(4.2+(Mc?1.9:.68)*Bell((Q-26.)/28.))*
                Ease((Q-RearEdge)/24.)*Ease((FrontEdge-Q)/27.);
            const double Curve=(Q<0.?-3.1:6.55)*Ease((FMath::Abs(Q)-12.)/63.)*
                Ease((Q-RearEdge)/19.)*Ease((FrontEdge-Q)/20.);
            const double Rail=.72;
            // Preserve the rounded far roof silhouette when reducing the
            // visible glass width. The lift tapers to zero before every
            // measured glazing edge and never changes the roof centre.
            const double Cap=Mc?0.:.64*Crown*Bell((Q+116.)/43.)*Ease((-Q-20.)/36.);
            const double Fade=Sat((A-Rail)/.087);
            const double CapLift=Cap*(A<=Rail?FMath::Pow(A/Rail,3.):
                1.-3.*Sq(Fade)+2.*Sq(Fade)*Fade+
                (3.*.087/Rail)*(Fade-2.*Sq(Fade)+Sq(Fade)*Fade));
            if(A<=Rail && Q>RearEdge+.001 && Q<FrontEdge-.001)
            {
                const double R=A/Rail;
                const auto EndY=Point(Q,U*Foot/Station(Q).W,1.);
                const double Running=Ease((Q-RearEdge)/19.)*Ease((FrontEdge-Q)/20.);
                const double YY=FMath::Lerp(FMath::Abs(EndY.Y),Top*R,Running);
                return {FMath::Lerp(EndY.X,Q+Curve*Sq(R),Running),Side*YY,FMath::Lerp(EndY.Z,H-Crown*Sq(R),Running)+CapLift};
            }
            const auto S=Station(Q);
            const auto Bond=Point(Q,Side*Foot/S.W,1.);
            if(Q<=RearEdge+.001||Q>=FrontEdge-.001)
                return Point(Q,U*Foot/S.W,1.);
            const double Run=Ease((Q-RearEdge)/19.)*Ease((FrontEdge-Q)/20.);
            const FVector B(Q+Curve,Side*Top,H-Crown);
            const FVector A0=FMath::Lerp(Point(Q,Side*Foot*.72/S.W,1.0),B,Run);
            const double T=(A-Rail)/(1.-Rail);
            if(DbRearDraw<=1.e-12)
                return FMath::Lerp(A0,Bond,T)+FVector(0.,Side*2.35,1.75)*FMath::Sin(PI*T)*Run;
            const double WingT=.085*T+.915*FMath::Pow(T,1.+6.50*DbRearDraw);
            FVector P=FMath::Lerp(A0,Bond,T);
            P.Y=FMath::Lerp(A0.Y,Bond.Y,WingT);
            return P+FVector(0.,Side*2.35,1.75)*FMath::Sin(PI*T)*Run+Z*CapLift;
        }
    };
}
