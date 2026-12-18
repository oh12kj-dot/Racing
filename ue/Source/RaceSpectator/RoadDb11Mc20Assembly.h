#pragma once
namespace EuroRoad
{
    // A black molded inner wheelhouse is visible through the MC20 alloy.
    // The old outer arch return alone left a clear ray to the opposite
    // painted quarter. Add a molded tub behind the existing return, outside
    // the swept tyre volume even at full lock. No exposed fender datum moves.
    inline void McInnerWheelhouse(FMesh& M,bool Front,double Hub,double Side)
    {
        const double Ahead=Front?57.:46., Behind=Front?46.:52.;
        const double Deep=Front?54.4:62.4;
        const auto Panel=[&](double Q,double T){
            const double A=FMath::Abs((Q-Hub)/(Q<Hub?Behind:Ahead));
            const double Upper=(Front?76.:78.)-(Front?16.:17.)*Sq(A);
            const double Lower=12.6+6.5*Sq(A);
            const double Mold=.94*FMath::Sin(PI*T)*(1.-.54*Sq(A));
            return FVector(Q,Side*(Deep-Mold),FMath::Lerp(Lower,Upper,T));
        };
        Strip(M,Hub-Behind,Hub+Ahead,23,13,Side<0.,Panel,FColor(22,25,28,179));
    }
    inline void Shell(FMesh& M,FMesh& Glass,const FSkin& S,FColor Paint)
    {
        const bool Mc=S.Mc;
        for(double Side:{-1.,1.})
        {
            const auto SideHole=Mc?Opening(McIntake):Opening(DbGill);
            const auto Head=Mc?Opening(McHead):Opening(DbHead);
            const auto Hood=Mc?Opening(McBonnetGills):Opening(DbBonnetGills);
            const auto Wall=[&](double Q,double V,double D){
                return S.Point(Q,Side,V)-Y*Side*(D+(Mc?McChannelDraw(Q,V):0.));
            };
            if(Mc) McFlank(M,S,Side,Wall,Paint);
            else
            {
                WithCuts(M,S.Rear,S.Front,SideHole,SideHole,Side<0.,
                    [&](double Q,double V){return Wall(Q,V,0.);},Paint,153,true,false);
                Lip(M,SideHole,Wall,2.75,Matrix,Side<0.);
                Well(M,SideHole,Wall,4.9,Under,Side<0.);
                for(int I=0;I<16;++I)
                    M.Line(Sample(SideHole,Wall,I/16.,.59,1.23),
                        Sample(SideHole,Wall,(I+1)/16.,.59,1.23),Y*Side,.61,Satin);
            }

            const auto Skin=[&](double Q,double U){return S.Point(Q,Side*U,1.);};
            Strip(M,S.Rear,S.RearEdge,18,32,Side>0.,Skin,Paint);
            WithCuts(M,S.FrontEdge,S.Front,Hood,Head,Side>0.,Skin,Paint,81);
            if(Mc)
            {
                // The production hood is a narrow, trapezoidal panel.
                // Its actual fine shut lines follow the formed sheet and
                // do not change the lamp/duct openings.
                const auto Bonnet=[&](double T){
                    const double W=FMath::Lerp(.452,.314,Ease(T));
                    return S.Point(FMath::Lerp(107.,204.,T),Side*W,1.)+Z*.075;
                };
                for(int J=0;J<31;++J)
                    M.Line(Bonnet(J/31.),Bonnet((J+1)/31.),Z,.126,Matrix);
                for(int J=0;J<21;++J)
                {
                    const auto Edge=[&](int K){
                        const double T=K/21.;
                        return S.Point(204.+3.6*(1.-T*T),Side*.314*T,1.)+Z*.075;
                    };
                    M.Line(Edge(J),Edge(J+1),Z,.126,Matrix);
                }
            }
            Strip(M,S.RearEdge,S.FrontEdge,112,21,Side>0.,[&](double Q,double U){
                const auto Frame=S.Station(Q);
                const BodyBuck::TStation<HeroRoad::FCanopy> At(S.RoofRows,S.NR,Q);
                const double Foot=At.Read(&HeroRoad::FCanopy::Foot);
                return S.Point(Q,Side*FMath::Lerp(Foot/Frame.W,1.,U),1.);
            },Paint);
            // Fixed points on top at the actual perimeter; separate trim
            // pieces use cuts in the same UV frame and cannot float.
            const auto Roof=[&](double Q,double U){return S.Roof(Q,Side*U);};
            const double BackHeader=Mc?-93.:-109.;
            const double FrontHeader=Mc?24.:-10.;
            const auto Pane=[&](FMesh& Layer,double A,double B,double In,double Out,FColor C,int R=22){
                Strip(Layer,A,B,R,22,Side>0.,[&](double Q,double U){return Roof(Q,FMath::Lerp(In,Out,U));},C);
            };
            Pane(Glass,S.RearEdge,BackHeader,0.,.695,GlassTone,36);
            Pane(Glass,FrontHeader,S.FrontEdge,0.,.697,GlassTone,36);
            Pane(M,BackHeader,FrontHeader,0.,.723,Mc?Carbon:FColor(27,32,38,114),37);
            Pane(M,S.RearEdge,BackHeader,.695,.746,Mc?Carbon:Matrix,36);
            Pane(M,FrontHeader,S.FrontEdge,.697,.74,Mc?Carbon:Matrix,36);
            // Seat the forward side glass in a tapered surround that runs
            // down to the A-post, instead of painting a tall opaque triangle
            // on the whole windshield flank. On both layers the two seam
            // curves come from the same evaluated roof buck.
            const auto GlazedWedge=[&](double Q0,double Q1,double U0,bool TaperTowardFront) {
                const auto Border=[&](double Q) {
                    const double T=Sat((Q-Q0)/(Q1-Q0));
                    const double Distance=TaperTowardFront?T:1.-T;
                    return FMath::Lerp(U0,.965,FMath::Pow(Distance,
                        TaperTowardFront?(Mc?1.21:1.61):1.38));
                };
                Strip(M,Q0,Q1,41,23,Side>0.,[&](double Q,double U){
                    return Roof(Q,FMath::Lerp(U0,Border(Q),U));
                },Matrix);
                Strip(Glass,Q0,Q1,41,23,Side>0.,[&](double Q,double U){
                    return Roof(Q,FMath::Lerp(Border(Q),.965,U));
                },GlassTone);
                Pane(M,Q0,Q1,.965,1.,Mc?Carbon:Matrix,37);
            };
            GlazedWedge(FrontHeader,S.FrontEdge,.74,true);
            const double B=Mc?-52.0:-63.0,A=Mc?-42.2:-51.2;
            if(Mc)
            {
                // MC20 door ends at the thin post. The white sail behind
                // the post remains a closed body panel, not a second window.
                Pane(M,S.RearEdge,BackHeader,.746,1.,Paint,36);
                Pane(M,BackHeader,B,.746,1.,Paint,25);
            }
            else
            {
                const double QuarterTip=-120.0;
                Pane(M,S.RearEdge,QuarterTip,.746,1.,Under,32);
                GlazedWedge(QuarterTip,BackHeader,.746,false);
                Pane(Glass,BackHeader,B,.746,.965,GlassTone);
            }
            Pane(M,BackHeader,B,.723,.746,Mc?Carbon:Matrix,25);
            Pane(M,B,A,.723,.965,Under,17);
            Pane(Glass,A,FrontHeader,.746,.965,GlassTone);
            Pane(M,A,FrontHeader,.723,.746,Mc?Carbon:Matrix,25);
            Pane(M,Mc?B:BackHeader,FrontHeader,.965,1.,Matrix,39);
            if(!Mc)
            {
                // Follow the continuous sill and C-pillar with cut French
                // blue/green trim at an actual crease, not a separate panel.
                for(int I=0;I<38;++I)
                {
                    const double Q=FMath::Lerp(-180.,65.,I/38.);
                    const double Q1=FMath::Lerp(-180.,65.,(I+1)/38.);
                    M.Line(Roof(Q,.731)+Z*.08,Roof(Q1,.731)+Z*.08,Z,.25,Matrix);
                }
            }
            for(bool Front:{false,true})
            {
                const double Hub=Front?S.Axle:-S.Axle;
                const double R=S.TireR(Front)+5.15;
                Strip(M,Hub-R,Hub+R,41,13,Side>0.,[&](double Q,double V){
                    const auto A0=Wall(Q,0.,0.);
                    return FVector(A0.X,FMath::Lerp(A0.Y,Side*62.9,V),A0.Z+1.02*Ease(V));
                },Under);
                if(Mc) McInnerWheelhouse(M,Front,Hub,Side);
            }
            const double Q=Mc?53.5:39.5;
            const FVector Base=Roof(Q,.978);
            const FVector Pod=Base+FVector(-5.75,Side*(Mc?19.35:18.84),2.74);
            M.Rod(Base-Y*Side*.71,Pod-Y*Side*5.6-Z*.81,1.71,Mc?Carbon:Under,21,1.73);
            M.Oval(Pod,{7.39,Mc?8.27:8.94,3.96},Mc?Carbon:Paint,32);
            M.Oval(Pod+FVector(-5.66,0.,.16),{1.47,6.31,2.68},Under,26);
            M.Oval(Pod+FVector(-6.52,0.,.16),{.81,5.88,2.26},Steel,26);
            // Wing and quarter adjacent panels are continuous; these cuts
            // are only narrow shut lines.
            for(double Shut:{Mc?-77.:-82.,Mc?59.:69.})
                for(int K=0;K<23;++K)
                {
                    const auto Pl=[&](double T){return Wall(Shut+6.6*T,.14+.81*T,-.122);};
                    M.Line(Pl(K/23.),Pl((K+1)/23.),Y*Side,.24,Under);
                }
            const double Handle=Mc?-55.:-48.;
            M.Line(S.Point(Handle-4.6,Side,.83)+.23*Y*Side,
                S.Point(Handle+4.6,Side,.84)+.23*Y*Side,Y*Side,.82,Mc?Matrix:Under);
        }
        M.Loft({{S.Rear+13.,61.,15.,19.},{-S.Axle-27.,59.,12.6,17.},
            {-S.Axle+34.,60.,12.4,17.},{0.,67.,12.4,18.},{S.Axle-30.,60.,12.7,17.},
            {S.Axle+29.,57.,13.3,18.},{S.Front-15.,65.,14.2,18.}},Under,.64,36);
        if(Mc)
        {
            // Rear glass clearly shows the dark mid-engine bay from above;
            // preserve carbon and metal rather than painting an opaque patch.
            M.Loft({{-172.,30.,72.,78.},{-159.,31.,68.,84.},{-114.,31.,68.,86.},
                {-105.,29.,69.,79.}},Carbon,.66,32);
            for(double Side:{-1.,1.})
            {
                M.Rod({-163.,Side*19.,76.},{-109.,Side*20.,82.},2.05,Matrix,16);
                M.Rod({-158.,Side*10.,79.},{-113.,Side*10.,83.},1.30,Satin,16);
            }
            for(int Slot=0;Slot<3;++Slot)
            {
                const double Q=-163.+17.*Slot, Span=15.+2.*Slot;
                M.Line(S.Roof(Q,-.225)-Z*.27,S.Roof(Q,.225)-Z*.27,Z,1.03,Under);
                M.Line({Q,-Span,S.Roof(Q,0.).Z-.78},{Q,Span,S.Roof(Q,0.).Z-.78},Z,.62,Matrix);
            }
        }
    }
}
struct FEuroCoach
{
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos;
    bool Mc;
    FColor Paint;
    FEuroCoach(bool Mc20,FColor C):Mc(Mc20),Paint(C){}
    int32 Build()
    {
        const EuroRoad::FSkin Skin(Mc);
        EuroRoad::Shell(M,Glass,Skin,Paint);
        EuroRoad::Face(M,Stop,Optics,Skin,Paint,PlatePos);
        EuroRoad::Headlamps(M,Optics,Skin);
        const int32 Start=M.P.Num();
        EuroRoad::Cabin(M,Skin);
        return Start;
    }
};
