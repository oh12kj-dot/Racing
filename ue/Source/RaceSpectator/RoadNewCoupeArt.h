// Included inside RoadArt after the shared mesh and colour definitions.
// Reference dimensions in cm, +X forward, +Y passenger side, Z=0 road plane.
// These coachworks have separate panel paths from the FR starter models.
#pragma once

constexpr FShape NewDimensions[]={
    {137.35,222.25,235.75,94.35,140.3,33.755,33.95, 58.,169.,4.,122.,54., 78.,87.,92.,98.,93.},
    {123.75,223.75,216.75,90.05,127.6,33.625,34.675, 80.,163.,19.,84.,47., 51.,76.,84.,92.,83.}
};

struct FNewCoach
{
    const bool Mid;
    const FShape& D;
    const FColor Paint;
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos;
    FNewCoach(int32 Family,FColor Tint):Mid(Family==4),D(NewDimensions[Family-3]),Paint(Tint) {}

    // Deck centreline, fender ridge and lower return are all traced on
    // one surface. The crease on the saloon ends in two squared blisters;
    // the smaller coupe has a higher arch and much lower centreline.
    FVector Skin(double Q,double U,double V=1.) const
    {
        const bool Front=Q>0.;
        const double End=Front?D.Nose:D.Tail,T=FMath::Abs(U),A=FMath::Abs(Q);
        const double Over=Sat((A-D.Axle)/(End-D.Axle));
        const double Tuck=Ease((A-D.Axle-40.)/(End-D.Axle-40.));
        const double Hip=Bell((A-D.Axle)/(Mid?59.:60.));
        const double Side=Mid ? 6.9*(1.-Hip) : 4.8*(1.-Bell(Sq((A-D.Axle)/55.)));
        // Measure the inward sweep separately from the side elevation.
        // At the corners the bumper turns in toward the undersill, rather
        // than retaining the vertical wall of the fender.
        const double Roll=(Mid?13.5:6.8)*Tuck*Sq(1.-V);
        const double Belt=D.BeltZ+(Front ? D.FenderZ-D.BeltZ:D.HaunchZ-D.BeltZ)*Ease(A/D.Axle);
        const double Top=FMath::Lerp(Belt,Front?D.NoseZ:D.TailZ,Sq(Over));
        const double Bulge=Mid ? (Front?8.7:3.9)*Hip*Bell((T-.80)/.22)
            + 4.7*Tuck*Bell((T-.78)/.24) : 2.8*Bell((T-.79)/.14)*Hip;
        const double Fold=Mid ? 3.65*Bell((V-.56)/.28) : 2.2*Bell((V-.58)/.14)-1.6*Bell((V-.74)/.08);
        const double Edge=Mid ? 5.1 : 3.6;
        const double Outer=D.Width-Side-2.0*Tuck-(1.-Hip)*Fold-5.5*Sq(1.-V)
             -Edge*Sq(Sq(Sq(V)))+1.08*Hip*Bell((V-.62)/.24)-Roll
             -(Mid?3.8:2.7)*Sq(Over)*Sq(Sq(T))*Tuck;
        const double Crease=Front ? (Mid ? -1.4*Bell((T-.55)/.08) :
            1.05*Bell((T-.38)/.057)+.98*Bell((T-.69)/.04))*Ease(Q/80.) : 0.;
        const double Height=Top+Bulge+Crease-(Mid?5.1:3.3)*Sq(Sq(Sq(T)))
            -(Mid?6.6:3.7)*Tuck*Sq(Sq(T));
        const double Rebate=Mid ? 2.2*Bell((V-.735)/.063)*Ease((.60-T)/.19) :
            6.4*Bell((V-.532)/.126)*Ease((.792-T)/.21)+2.15*Bell((V-.341)/.054);
        const double Shoulder=Front ? (Mid ? 4.3 : 2.5)*Bell((V-.445)/.093)*Bell((T-.72)/.31)
            : Rebate+(Mid?14.4:10.3)*Sq(1.-V)+(Mid?2.1:3.1)*Bell((V-.248)/.111)*Ease((T-.52)/.34);
        const double Depth=Shoulder+(Mid ? 16.:9.)*Sq(T)+6.6*Sq(Sq(T))+3.8*Sq(1.-V)
            +(Front?(Mid?4.:5.)*Sq(V)+.9*Bell((V-.39)/.1):4.9*Bell((V-.55)/.22)*Bell(U/.51)+3.*Sq(V));
        // Keep the bumper skin on its specified end plane despite the
        // varying longitudinal draw-in at the upper and lower returns.
        const double Plane=Front?(Mid?1.74:.8):2.05;
        const double Run=End-D.Axle-40.;
        const double EndTravel=Depth-Plane+(Mid?12.2:6.1)*Sq(Sq(T))*(.62+.38*Sq(1.-V));
        // A monotone longitudinal sweep keeps the welded fender normal
        // from turning backwards when a corner is heavily tucked.
        const double Along=Sat((A-D.Axle-40.)/Run);
        const double XShift=FMath::Pow(Along,1.12)*FMath::Min(.83*Run,EndTravel);
        return {Q+(Front?-1.:1.)*XShift,U*Outer,
            FMath::Lerp(12.+(Front?(Mid?4.8:2.8):(Mid?11.57:8.92))*Tuck*Sq(T),Height,V)};
    }

    // P maps the outside [-1,1] square onto a skin patch; Rim maps a
    // signed superellipse to the hole. Turn the lip into a recessed throat
    // rather than drawing dark polygons over a painted backing plane.
    template<class PatchFn,class RimFn>
    void Recess(PatchFn P,RimFn Rim,FVector Out,double Power,double Depth,FColor Surround,
                FColor Edge,bool Lens=false)
    {
        constexpr int32 N=64;
        const auto Loop=[&](int K,int J) {
            const double A=K*2.*UE_DOUBLE_PI/N, C=FMath::Cos(A),S=FMath::Sin(A);
            const double Max=FMath::Max(FMath::Abs(C),FMath::Abs(S));
            if(!J) return P(C/Max,S/Max);
            const double Scale=J==1 ? 1.048 : J==2 ? 1. : J==3 ? .947 : .90;
            const double Inset=J==1 ? -.04 : J==2 ? .08 : J==3 ? .92 : Depth;
            return Rim(FMesh::Round(C,Power)*Scale,FMesh::Round(S,Power)*Scale)-Inset*Out;
        };
        // U,V tangents can follow different coordinate systems for a
        // door, hood or rear valance. Match the local outward normal.
        const double Orient=FVector::DotProduct(FVector::CrossProduct(P(1.,0.)-P(-1.,0.),P(0.,1.)-P(0.,-1.)),Out);
        const auto Ring=[&](int Row,int Rows,FColor Colour) {
            M.Patch(Rows,N,[&](int J,int K){return Loop(Orient<0.? (N-K)%N:K,Row+J);},Colour,true);
        };
        // The former single outer ring bridged the full distance with
        // one chord, leaving pointed diagonal creases on the nose. Sweep
        // from the square to the actual rim on several curved sections.
        M.Patch(7,N,[&](int J,int K){
            const int L=Orient<0.?(N-K)%N:K;
            if(J==6) return Loop(L,2);
            const double T=J/5.,Angle=L*2.*UE_DOUBLE_PI/N,C=FMath::Cos(Angle),B=FMath::Sin(Angle);
            const double H=FMath::Max(FMath::Abs(C),FMath::Abs(B));
            const double U=C/H,V=B/H;
            const FVector Start=P(U,V),End=Loop(L,1);
            // Approximate the local UV of the rim in the tangent basis
            // before evaluating the bulge. Do not move the shared edges.
            const FVector Du=(P(1.,V)-P(-1.,V))*.5, Dv=(P(U,1.)-P(U,-1.))*.5;
            const double U1=FMath::Clamp(U+FVector::DotProduct(End-Start,Du)/FMath::Max(.01,Du.SizeSquared()),-1.,1.);
            const double V1=FMath::Clamp(V+FVector::DotProduct(End-Start,Dv)/FMath::Max(.01,Dv.SizeSquared()),-1.,1.);
            const FVector Curve=P(FMath::Lerp(U,U1,T),FMath::Lerp(V,V1,T))-FMath::Lerp(Start,P(U1,V1),T);
            return FMath::Lerp(Start,End,T)+Out*FVector::DotProduct(Curve,Out);
        },Surround,true);
        Ring(2,2,Edge); Ring(3,2,Lens?Black:Carbon);
        const auto Cover=[&](FMesh& Part,int Row,FVector Centre,FColor Colour){
            const int I=Part.P.Num();
            Part.Vertex(Centre,Out,Colour);
            for(int K=0;K<N;++K) Part.Vertex(Loop(K,Row),Out,Colour);
            for(int K=0;K<N;++K) Part.Tri(I,I+1+K,I+1+(K+1)%N);
        };
        Cover(M,4,Rim(0.,0.)-Depth*Out,Inlet);
        if(Lens) Optics.Lens(Out.X<0.,Out,Rim,Power,.08,Out.X<0.?.63:1.14);
    }
    static constexpr double Opening=.895;
    void Shell()
    {
        const auto Deck=[&](double From,double To,double L,double R,int Rows,int Cols) {
            M.Patch(Rows,Cols,[&](int J,int K) {
                return Skin(FMath::Lerp(To,From,double(J)/(Rows-1)),FMath::Lerp(L,R,double(K)/(Cols-1)));
            },Paint);
        };
        Deck(-D.Tail,-D.Hatch,-1.,1.,20,49);
        const double Seam=Mid?D.Nose-61.:D.Nose;
        Deck(D.Cowl,Seam,-1.,1.,40,53);
        if(Mid) Deck(Seam,D.Nose,-.546,.546,23,37);
        for(double S:{-1.,1.})
        {
            Deck(-D.Hatch,D.Cowl,S>0.?Opening:-1.,S>0.?1.:-Opening,61,9);
            if(Mid)
            {
                // Laid-back headlight wells in the front wings, not in
                // the bumper below. Four points around a deep projector.
                const auto Patch=[&](double U,double V){return Skin(Seam+30.5*(1.+V),S*(.773+.227*U));};
                const auto Lens=[&](double U,double V){return Patch(.687*U-.14*V,.73*V-.074-.126*U);};
                const FVector Out=FVector(.39,S*.15,1.).GetSafeNormal();
                Recess(Patch,Lens,Out,.86,6.,Paint,Black,true);
                // Projector is aimed out of the sloping well; the outer
                // four elements have separate reflector surfaces.
                const FVector Centre=Lens(.025,.01)-Out*3.65;
                Optics.Projector(M,Centre,FVector(.643,.13*S,.85),5.2);
                for(double H:{-.55,.55}) for(double V:{-.48,.48})
                {
                    const FVector L=Lens(H,V)-Out*1.7;
                    Optics.Reflectors.Rod(L-Out*2.,L,1.72,Steel,12);
                    M.Oval(L+.18*Out,{1.55,1.15,.74},Ice,12);
                }
            }
            // Arches wrap the real world-space hub positions. A short
            // rolled lip and enclosed liner hide the back of the fender.
            const auto Side=[&](auto At,int Count,bool Well,double Low=0.,double High=1.) {
                const auto Edge=[&](int K,double V) {
                    const FVector2D A=At(S>0.?K:Count-1-K);
                    const double F=(A.Y-12.)/(Skin(A.X,S).Z-12.);
                    return Skin(A.X,S,FMath::Lerp(F,1.,V));
                };
                M.Patch(22,Count,[&](int J,int K){return Edge(K,FMath::Lerp(High,Low,J/21.));},Paint);
                if(!Well) return;
                M.Patch(3,Count,[&](int J,int K){
                    const FVector A=Edge(K,0.);
                    return A-Y*S*(J==0?0.:J==1?.42:1.33)-Z*(J?.38:0.);
                },Paint);
                M.Patch(3,Count,[&](int J,int K){
                    const FVector A=Edge(K,0.);
                    const double Inner=Mid&&A.X>0.?47.4:52.;
                    // The inner tub opens above the rolled outer lip.
                    // Do not enlarge the visible opening to gain this room.
                    const double Relief=2.93*Ease((A.Z-40.)/30.);
                    return J==0 ? A-1.25*S*Y-.38*Z : FVector(A.X,S*Inner,J==1?A.Z+Relief:11.9);
                },Inlet);
            };
            const auto Run=[&](double From,double To,double L=0.,double H=1.){
                Side([&](int K){return FVector2D(FMath::Lerp(From,To,K/35.),12.);},36,false,L,H);
            };
            const double FrontArc=D.FrontR+3.9,RearArc=D.RearR+3.8;
            for(double A:{-D.Axle,D.Axle})
            {
                const double R=A<0.?D.RearR:D.FrontR;
                const double Arc=A<0.?RearArc:FrontArc;
                Side([&](int K){
                    if(!K||K==66) return FVector2D(A+(K?Arc:-Arc),12.);
                    const double T=(K-1)*UE_DOUBLE_PI/64.;
                    // A short splay at the bottom avoids coincident end vertices
                    // where the leading/trailing returns reach the belt.
                    const double Slope=FMath::Sin(T);
                    // Raise only the crown of the arch for wheel compression;
                    // the side profile keeps the original lower arch width.
                    return FVector2D(A-(Arc-.32)*FMath::Cos(T),R+(Arc+(A>0.?2.75:1.63))*Slope);
                },67,true);
            }
            Run(-D.Tail,-D.Axle-RearArc);
            Run(D.Axle+FrontArc,D.Nose);
            if(Mid)
            {
                const double Back=-D.Axle+RearArc;
                Run(Back,-35.,0.,.16); Run(Back,-35.,.835,1.);
                Run(-35.,D.Axle-FrontArc);
                const auto Panel=[&](double U,double V) {
                    return Skin(FMath::Lerp(Back,-35.,.5+.5*U),S,.4975+.3375*V);
                };
                const auto In=[&](double U,double V){return Panel((.43+.112*V)*U-.306*V-.04,.825*V-.02);};
                Recess(Panel,In,S*Y,.41,10.,Paint,Black);
                for(double V:{-.045,.035}) M.Rod(In(-.91,V)-S*Y*1.3,In(.91,V)-S*Y*1.3,.58,FColor(61,69,77,119),6);
                // Door sculpture sweeps into the mid-engine intake.
                M.Patch(7,43,[&](int J,int K){
                    const double U=K/42.,V=J/6.;
                    return Skin(FMath::Lerp(74.,-43.,U),S,.25-.087*U+.131*Sq(Sq(U))+.06*V)
                        +Y*S*(.11+1.19*FMath::Sin(V*UE_DOUBLE_PI)*U);
                },Paint);
                M.Patch(3,15,[&](int J,int K){
                    const double U=K/14.;
                    return Skin(D.Axle+39.+14.8*U,S,.765+.021*J-.047*U)+Y*S*.37;
                },Gold);
            }
            else Run(-D.Axle+RearArc,D.Axle-FrontArc);
            for(double End:{-1.,1.})
                M.Patch(2,45,[&](int J,int K){
                    const double T=K/44.;
                    const double Q=End>0.?D.Cowl-7.-7.*Sq(T) : Mid?-40.+12.*Sq(1.-T):-70.+9.*Sq(1.-T)-5.*T;
                    return Skin(Q+J*.36,S,.105+.895*T)+.25*S*Y;
                },Black);
            const double W=D.Width-11.;
            M.Patch(3,45,[&](int J,int K){
                const double U=K/44., Q0=FMath::Lerp(-D.Axle+RearArc,D.Axle-FrontArc,U);
                return Skin(Q0,S,.124+.027*J+.07*Sq(2.*U-1.))+.38*S*Y;
            },Paint);
            M.Loft({{-D.Axle+40.,3.8,12.,20.,S*(W+2.)},{-30.,5.,11.8,19.,S*W},
                {54.,4.,12.,18.,S*W},{D.Axle-40.,3.4,12.,17.,S*(W+2.)}},Mid?Paint:Black,.36,18);
            const FVector Handle=Skin(Mid?-29.:-54.,S,Mid?.831:.798);
            M.Oval(Handle,{8.4,1.84,2.43},Black,16);
            M.Oval(Handle+Y*S*1.48,{7.72,1.45,1.68},Paint,18);
            MirrorAssembly(M,Mid?4:3,Skin(D.Cowl-25.,S,.978),S,Paint);
            M.Patch(2,48,[&](int J,int K){
                const double T=K/47.;
                return Skin(FMath::Lerp(D.Cowl,D.Nose-7.,T),S*((Mid?.59:.74)-T*(Mid?.15:.19)+J*.004))+.135*Z;
            },Hide);
        }
        M.Loft({{-D.Tail+21.,49.,11.9,15.},{-D.Axle,52.,11.9,15.},{0.,75.,11.9,15.},
            {D.Axle,Mid?47.4:52.,11.9,15.},{D.Nose-16.,48.,12.,15.}},Inlet,.24,16);
    }
    void Canopy()
    {
        const auto Roof=[&](double T,double U){
            const double H=Mid ? 5.6*Sq(2.*T-1.)+3.8*Sq(1.-T)-.78 : 6.6*Sq(2.*T-1.);
            const double Cross=Sq(U);
            const double Q=FMath::Lerp(-D.Crown,D.Brow,T)+(2.*T-1.)*((Mid?12.15:10.46)*Cross-.99);
            return FVector(Q,U*(D.Eave+2.8*FMath::Sin(T*UE_DOUBLE_PI)),
                D.Height-H-(Mid?3.81:3.29)*Cross-1.68*Sq(Cross)-1.21*Sq(2.*T-1.)*Cross);
        };
        M.Patch(25,35,[&](int J,int K){return Roof(1.-J/24.,K/17.-1.);},Mid?Paint:Carbon);
        M.Patch(25,35,[&](int J,int K){return Roof(J/24.,K/17.-1.)-Z*.81;},Fabric);
        for(double S:{-1.,1.})
        {
            const auto Wind=[&](double T,double U){
                const FVector A=Skin(S>0.?D.Cowl:-D.Hatch,U*Opening);
                const double Arch=4.*T*(1.-T)*(S<0.&&Mid?4.4:6.18);
                return FMath::Lerp(A,Roof(S>0.?1.:0.,U),T)+Z*Arch+X*(S*.4*(1.-Sq(U))*Arch);
            };
            const auto Pane=[&](double T,double U){
                const FVector Base=Skin(FMath::Lerp(-D.Hatch,D.Cowl,U),S*Opening);
                return FMath::Lerp(Base,Roof(U,S),T)+Z*(4.*T*(1.-T)*FMath::Lerp(Mid?4.4:6.18,6.18,U));
            };
            const auto Edge=[&](int K,double T){
                switch(K)
                {
                    case 0:return 0.;
                    case 1:return Mid?.224+.124*Sq(1.-T)+.16*Sq(T):.206+.054*Bell((T-.04)/.24)+.109*Sq(T);
                    case 2:return Mid?.397+.059*T:.38+.034*T;
                    case 3:return Mid?.426+.059*T:.417+.034*T;
                    case 4:return .939-.013*Sq(T);
                    default:return 1.;
                }
            };
            for(int B=0;B<5;++B){
                FMesh& Mesh=B%2 ? Glass : M;
                Mesh.Patch(21,29,[&](int J,int K){
                    const double T=J/20.;
                    return Pane(T,FMath::Lerp(Edge(B,T),Edge(B+1,T),S>0.?1.-K/28.:K/28.));
                },B%2?Ice:B==2?Black:Paint);
            }
            // Broader opaque return on the G87 as well: backlight
            // glass cannot run right out to the rear fender side.
            const bool Hatch=S<0.;
            const auto Rail=[&](double T){
                return !Hatch?.968:Mid?.772+.106*T-.055*Sq(2.*T-1.):.791+.121*T-.034*Sq(2.*T-1.);
            };
            Glass.Patch(21,37,[&](int J,int K){return Wind(J/20.,S*(K/18.-1.)*Rail(J/20.));},Ice);
            BondedGlassMask(M,[&](double V,double U){return Wind(V,U*Rail(V));},S,
                S<0.?.087:.051,S<0.?.081:.063);
            for(double Sign:{-1.,1.})
            {
                M.Patch(21,9,[&](int J,int K){
                    const double T=J/20.;
                    return Wind(T,Sign*FMath::Lerp(Rail(T),1.,Sign<0.?K/8.:1.-K/8.));
                },Paint);
                for(int J=0;J<20;++J)
                    M.Rod(Wind(J/20.,Sign*Rail(J/20.)),Wind((J+1)/20.,Sign*Rail((J+1)/20.)),.93,Black,7);
            }
            for(double V:{0.,1.}) for(int K=0;K<36;++K)
            {
                M.Rod(Wind(V,(K/18.-1.)*Rail(V)),Wind(V,((K+1)/18.-1.)*Rail(V)),V?.65:.87,Black,6);
                M.Rod(Pane(V,K/36.),Pane(V,(K+1)/36.),V?1.46:.91,V?Paint:Black,7);
            }
            if(S<0.) for(int J=1;J<=11;++J) {
                const double V=.04+J*.076;
                M.Patch(2,32,[&](int I,int K){
                    return Wind(V+.002*I,(K/15.5-1.)*.97*Rail(V))-Z*.19;
                },FColor(91,65,44,158));
            }
            if(S>0.)
            {
                // Wipers originate in the cowl seal, and end in thin blades
                // resting on the curvature of the windshield.
                const auto Wiper=[&](double T,double U){return Wind(T,U)+.64*X+.27*Z;};
                for(double B:{-.57,.14})
                {
                    M.Rod(Wiper(.006,B+.15),Wiper(.068,B-.023),.68,Black,8,.66);
                    for(int J=0;J<10;++J)
                        M.Rod(Wiper(.072+.009*J,B+.052*J),Wiper(.072+.009*(J+1),B+.052*(J+1)),.43,Black,7,.67);
                }
            }
            for(int J=0;J<20;++J) for(int E:{0,1,4,5})
            {
                const auto P=[&](double T){return Pane(T,Edge(E,T));};
                M.Rod(P(J/20.),P((J+1)/20.),E==0||E==5?2.4:1.11,E==0||E==5?Paint:Black,8);
            }
        }
    }

    void Fascia(bool Front)
    {
        const double Q=Front?D.Nose:-D.Tail;
        const FVector Out=Front?X:-X;
        const auto At=[&](double U,double V,double Depth=0.){return Skin(Q,U,V)-Out*Depth;};
        enum class ETile { Paintwork, Lamp, Kidney, Intake, Pipes, Strip };
        const auto Tile=[&](double A,double B,double Low,double High,ETile Type){
            const double S=A+B>0.?1.:-1.;
            const auto P=[&](double U,double V){return At(FMath::Lerp(A,B,.5+.5*U),FMath::Lerp(Low,High,.5+.5*V));};
            const bool Lamp=Type==ETile::Lamp, Kidney=Type==ETile::Kidney, Pipes=Type==ETile::Pipes;
            const bool Centre=A*B<0.;
            const FColor Surround=Pipes||Type==ETile::Strip?Carbon:Paint;
            if(Type==ETile::Paintwork||Type==ETile::Strip)
            {
                M.Patch(17,25,[&](int J,int K){return P((Front?1.:-1.)*(K/12.-1.),J/8.-1.);},Surround);
                return;
            }
            const auto Rim=[&](double U,double V){
                const double T=U*S;
                if(Pipes) return P(.878*U,.796*V);
                if(Kidney) return P(.903*U*(1.+.054*V),.600*V-.117+.041*T);
                if(Lamp)
                {
                    if(Front) return P(.928*U, (.419+.116*T)*V+.231*T+.064);
                    if(Mid)
                    {
                        const double Off=.35+.65*(.5+.5*T);
                        return P(.94*U,(.429+.055*T)*V+.031*T-.089-.258*Bell((Off-.78)/.222)
                            +.24*Sq(Sq(Sq(Off))));
                    }
                    return P(.912*U,.574*V+.05*T+.098*Bell((T-.36)/.4));
                }
                if(Mid)
                {
                    if(Centre) return P((.807-.115*V)*U,.371*V-.323);
                    return P(.869*U-.042*S*V+.006*S,.509*V-.13-.198*Bell((.69+.31*T-.78)/.24));
                }
                return P(.886*U*(1.-.043*V)+.034*S*V,(Centre?.826:.769)*V-.025);
            };
            Recess(P,Rim,Out,Pipes?.34:Kidney?.32:Lamp?(Mid?.54:.46):Mid?.214:.18,
                Lamp?5.8:Pipes?16.:10.,Surround,Pipes?Carbon:Black,Lamp);
            if(Pipes)
            {
                const int Count=Mid?1:2;
                for(int I=0;I<Count;++I)
                {
                    const FVector C=Rim(Mid?0.:S*(I?.438:-.438),.01)+Out*1.5;
                    const double R=Mid?5.9:4.72;
                    const auto Ring=[&](int J,int K) {
                        const double A0=K*2.*UE_DOUBLE_PI/32.;
                        const double Rad[]={R,R,R-.27,R-.73,R-.78};
                        const double L[]={-13.,-.38,.04,-.12,-12.};
                        return C+Out*L[J]+Rad[J]*(Y*FMath::Cos(A0)-Z*FMath::Sin(A0));
                    };
                    M.Patch(3,32,[&](int J,int K){return Ring(J,K);},Steel,true);
                    M.Patch(2,32,[&](int J,int K){return Ring(J+2,K);},Bright,true);
                    M.Patch(2,32,[&](int J,int K){return Ring(J+3,K);},Inlet,true);
                }
                return;
            }
            if(Lamp)
            {
                const auto Line=[&](double U,double V,double W,double H,double R,FColor C,bool Brake=false) {
                    for(int I=0;I<6;++I)
                    {
                        const auto Pos=[&](double T){
                            return Rim(S*FMath::Lerp(U,W,T),FMath::Lerp(V,H,T))-Out*2.63;
                        };
                        const FVector L=Pos(I/6.),Right=Pos((I+1)/6.);
                        M.Rod(L,Right,R,C,8);
                        if(Brake) Stop.Rod(L+.58*Out,Right+.58*Out,R*.972,Hot,8);
                    }
                };
                if(Front)
                {
                    const FVector C=Rim(.24*S,.17)-Out*3.64;
                    Optics.Projector(M,C,X+.57*S*Y+.056*Z,4.37);
                    Line(-.83,-.19,-.38,-.03,.75,Ice); Line(-.38,-.03,-.04,-.51,.86,Ice);
                    Line(-.04,-.51,.5,-.54,.86,Ice); Line(.5,-.54,.705,.49,.95,Ice);
                    Line(.74,.52,.849,.38,.51,FColor(150,88,26,68));
                }
                else if(Mid)
                {
                    // Reflector blades are behind the light guide; fine
                    // separators catch light without painting the lens red.
                    for(int I=0;I<10;++I)
                    {
                        const double K=-.77+I*.171;
                        M.Rod(Rim(S*K,-.24)-Out*3.45,Rim(S*(K+.012),.52)-Out*2.88,
                            .30,FColor(103,72,74,127),6,.74);
                    }
                    Line(-.85,.03,.82,.07,.74,Ruby,true);
                    Line(-.62,-.44,.52,-.46,.42,FColor(110,37,37,88));
                    for(double U:{-.42,-.16,.1,.36}) Line(U,.13,U+.10,.42,.54,Ruby,true);
                }
                else
                {
                    for(int I=0;I<9;++I)
                    {
                        const double K=-.65+I*.163;
                        M.Rod(Rim(S*K,-.54)-Out*3.48,Rim(S*K,.62)-Out*3.16,
                            .32,FColor(105,63,66,132),7,.82);
                    }
                    Line(-.83,.18,-.066,.164,1.23,Ruby,true);
                    Line(-.066,.164,.39,.611,1.61,Ruby,true);
                    Line(.39,.611,.75,.34,1.67,Ruby,true);
                    Line(.75,.34,.785,-.43,1.42,Ruby,true);
                    Line(-.67,-.43,-.11,-.47,.65,Steel);
                }
                return;
            }
            if(Mid&&!Centre)
            {
                // A pair of projecting horizontal fins straddles the side duct.
                for(double V:{-.43,.18,.72})
                    M.Patch(5,33,[&](int J,int K){
                        const double Dp[]={5.6,1.25,.71,1.26,4.9},Offset[]={-.067,-.078,0.,.075,.084};
                        return Rim(.978*(K/16.-1.),V+Offset[J])-Out*Dp[J];
                    },FColor(51,55,59,120));
                M.Patch(3,31,[&](int J,int K){
                    return Rim(S*(-.69+1.36*K/30.),.706+.052*J)-Out*.46;
                },Steel);
                for(double U:{-.46,.46})
                    M.Rod(Rim(U,-.95)-Out*4.2,Rim(U,.95)-Out*4.2,.53,Carbon,6);
                return;
            }
            const int Rows=Kidney?2:Mid?2:3;
            for(int I=-Rows;I<=Rows;++I)
            {
                const double V=.707*I/Rows;
                M.Patch(4,23,[&](int J,int K){
                    const double Dp[]={6.,2.9,2.9,5.1},Offset[]={-.052,-.042,.044,.061};
                    return Rim(.932*(K/11.-1.),V+Offset[J])-Out*Dp[J];
                },Kidney?FColor(43,46,51,102):Black);
            }
            if(!Kidney)
                for(int K=-4;K<=4;++K) M.Rod(Rim(K*.186,-.79)-Out*5.,Rim(K*.186,.79)-Out*5.,.31,Carbon,5);
        };
        if(Front)
        {
            const double Bottom=Mid?.775:.483;
            const double Centre=Mid?.427:.517;
            Tile(-Centre,Centre,0.,Bottom,ETile::Intake);
            if(Mid) Tile(-1.,1.,Bottom,1.,ETile::Paintwork);
            for(double S:{-1.,1.})
            {
                Tile(S>0.?Centre:-1.,S>0.?1.:-Centre,0.,Bottom,ETile::Intake);
                if(!Mid)
                {
                    Tile(S>0.?0.:-.467,S>0.?.467:0.,Bottom,1.,ETile::Kidney);
                    Tile(S>0.?.467:-1.,S>0.?1.:-.467,Bottom,1.,ETile::Lamp);
                }
                else
                {
                    // Join the three openings with the lower graphite valance.
                    // Trapezoidal struts are independent of the recessed louvres.
                    M.Patch(4,34,[&](int J,int K){
                        const double T=K/33.;
                        return At(S*(.935*T),.019+.032*J,-.54);
                    },Carbon);
                    M.Patch(7,6,[&](int J,int K){
                        const double T=J/6.,U=K/5.;
                        return At(S*(.383-.096*T+(.084+.068*T)*U),.069+.333*T,-.54);
                    },Carbon);
                    M.Patch(3,33,[&](int J,int K){
                        return At(S*.303*K/32.,.398+.02*J,-.5);
                    },Carbon);
                }
            }
            if(!Mid)
            {
                M.Patch(4,49,[&](int J,int K){
                    const double U=(K/24.-1.)*.55;
                    return At(U,.408+.021*J,-.51)-Z*(1.7*Sq(U));
                },Black);
                M.Patch(2,49,[&](int J,int K){return At(.87*(K/24.-1.),.931+.006*J,-.22);},Hide);
                // The front plate is fixed to the bridge between the two air paths.
                const FVector P=At(0.,.426,-1.96);
                M.Loft({{P.X-2.,21.,P.Z-4.85,P.Z+4.85},{P.X,20.,P.Z-4.4,P.Z+4.4}},Black,.22,16);
                M.Loft({{P.X-.4,19.45,P.Z-4.2,P.Z+4.2},{P.X+.22,19.1,P.Z-3.9,P.Z+3.9}},Steel,.18,16);
                for(double S:{-1.,1.}) M.Rod(P+X*.22+S*17.*Y,P+X*.48+S*17.*Y,.47,Black,7);
            }
            M.Patch(4,61,[&](int J,int K){
                return At(K/30.-1.,.0,-.73*J)+(1.8-J*.94)*Z;
            },Black);
            return;
        }
        const double Top=Mid?.664:.623;
        const double Split=Mid?.35:.529;
        if(Mid)
        {
            Tile(-Split,Split,Top,.754,ETile::Paintwork);
            Tile(-Split,Split,.754,.858,ETile::Strip);
            Tile(-Split,Split,.858,1.,ETile::Paintwork);
            M.Patch(6,47,[&](int J,int K){
                const double U=(K/23.-1.)*.39;
                return At(U,.753+.021*J,-.54);
            },Black);
            M.Patch(3,49,[&](int J,int K){return At((K/24.-1.)*.405,.854+.008*J,-.88);},Hide);
            M.Patch(2,45,[&](int J,int K){return At((K/22.-1.)*.39,.742+.006*J,-.63);},Steel);
        }
        else Tile(-Split,Split,Top,1.,ETile::Paintwork);
        Tile(-1.,1.,.27,Top,ETile::Paintwork);
        Tile(-.214,.214,0.,.27,ETile::Strip);
        for(double S:{-1.,1.})
        {
            Tile(S>0.?Split:-1.,S>0.?1.:-Split,Top,1.,ETile::Lamp);
            Tile(S>0.?.214:-.579,S>0.?.579:-.214,0.,.27,ETile::Pipes);
            Tile(S>0.?.579:-1.,S>0.?1.:-.579,0.,.27,ETile::Paintwork);
            for(double U:{.105,.204,.584}) M.Rod(At(S*U,.0,-.37),At(S*U,.232,-.42),.7,Black,6);
            if(Mid) for(int K=0;K<8;++K)
                M.Rod(At(S*(.631+K*.031),.325,-.51),At(S*(.631+(K+1)*.031),.325,-.51),.89,Ruby,7);
            else
            {
                M.Patch(25,4,[&](int J,int K){return At(S*(.82+.025*K),.19+J*.016,-.46);},Black);
                for(int K=0;K<14;++K) M.Rod(At(S*.864,.28+K*.018,-.91),At(S*.864,.28+(K+1)*.018,-.91),1.02,Ruby,7);
            }
        }
        M.Patch(5,55,[&](int J,int K){
            const double U=.873*(K/27.-1.);
            const double Rise[]={.03,.7,2.34,2.51,.04},Dist[]={8.,5.,1.5,-1.,0.};
            return Skin(Q+Dist[J],U)+Z*(Rise[J]*(1.-Sq(U)));
        },Mid?Paint:Carbon);
        // A continuous inset diffuser bridges the open exhaust pockets.
        for(double S:{-1.,1.})
        {
            M.Patch(7,25,[&](int J,int K){
                const double U=.578+.422*K/24.;
                const double H=.27-(Mid?.213:.183)*Ease((U-.578)/(Mid?.27:.229));
                return At(S*U,H*J/6.,-.36-.22*Sq(J/6.));
            },Carbon);
            M.Patch(2,43,[&](int J,int K){
                const double U=.78*K/42.;
                return At(S*U,(Mid?.317:.343)+.015*J-.066*Ease((U-.52)/.26),-.61);
            },Mid?Black:Hide);
            // The outer bumper has a rolled lower return. Keep the
            // bright shoulder continuous instead of a straight hanging end.
            M.Patch(6,32,[&](int J,int K){
                const double V=J/5., T=K/31.;
                return Skin(FMath::Lerp(-D.Tail,-D.Axle-D.RearR-4.9,T),S,
                    (Mid?.057:.087)*(1.-.91*Ease(T))*V)
                    +S*Y*(.16+.24*FMath::Sin(V*UE_DOUBLE_PI));
            },Carbon);
            if(!Mid) M.Patch(4,37,[&](int J,int K){
                const double U=.564*K/36.;
                return At(S*U,.652+.003*J-.045*Ease((U-.42)/.25),-.31);
            },Hide);
        }
        // Stroke the actual stamped metal shelf at the plate recess.
        for(double S:{-1.,1.})
        {
            M.Patch(5,34,[&](int J,int K){
                const double U=.62*K/33.,W=J/4.;
                return At(S*U,.543+.032*W-.044*Sq(U/.62),-.19-.42*Bell(W-.5));
            },Paint);
            if(!Mid) M.Patch(3,33,[&](int J,int K){
                const double U=.50*K/32.;
                return At(S*U,.385+.006*J+.042*Sq(Sq(U/.50)),-.34);
            },Hide);
        }
        const FVector Plate=At(0.,Mid?.468:.514,Mid?-1.9:-3.5);
        PlatePos=Plate-1.5*X;
        M.Loft({{Plate.X-1.,17.,Plate.Z-6.31,Plate.Z+6.31},{Plate.X+4.,18.,Plate.Z-7.,Plate.Z+7.}},Black,.2,20);
        M.Loft({{Plate.X-1.3,15.9,Plate.Z-5.4,Plate.Z+5.4},{Plate.X-.5,15.9,Plate.Z-5.4,Plate.Z+5.4}},Steel,.18,20);
    }
    void Cabin()
    {
        // Leave the seating volume hollow. Roof, rear bulkhead and sill
        // closures are distinct from the seats, pedals and centre tunnel.
        const FColor Stitch(179,40,45,195),Leather(35,36,40,170),Slate(81,85,91,155);
        M.Loft({{Mid?-84.:-99.,64.,13.,18.},{-48.,74.,13.,17.},{68.,69.,13.,18.}},Fabric,.2,20);
        if(Mid)
            M.Loft({{-176.,56.,22.,79.},{-117.,57.,18.,78.},{-88.,63.,18.,81.},
                {-81.,63.,18.,65.}},Fabric,.24,18);
        else
        {
            M.Loft({{-178.,61.,19.,92.},{-145.,65.,18.,94.},{-134.,65.,18.,85.},
                {-126.,64.,16.,42.},{-83.,58.,18.,34.}},Leather,.24,20);
            for(double S:{-1.,1.})
                M.Oval({-142.,S*32.,96.},{8.,13.,8.},Leather);
        }
        M.Loft({{58.,69.,14.,60.},{D.Cowl+1.,67.,14.,73.}},Fabric,.19,18);
        for(double S:{-1.,1.})
        {
            const double V=37.*S;
            M.Loft({{Mid?-82.:-93.,4.,17.,71.,S*63.},{-38.,4.,17.,76.,S*69.},
                {39.,4.,17.,76.,S*69.},{76.,5.,17.,73.,S*64.}},Leather,.29,16);
            // Close the upper door lining up to the window scraper. The
            // taller G87 previously exposed the inside of the painted shell.
            const auto WindowLedge=[&](double U,double V){
                const double Q=FMath::Lerp(Mid?-71.:-81.,D.Cowl,U);
                const FVector B=Skin(Q,S*Opening);
                const FVector A(Q,S*(65.23-4.12*Sq(2.*U-1.)),72.66);
                return FMath::Lerp(A,B,V)+Z*(2.13*4.*V*(1.-V));
            };
            M.Patch(8,38,[&](int J,int K){
                return WindowLedge(S>0.?K/37.:1.-K/37.,J/7.);
            },Leather);
            M.Patch(3,38,[&](int J,int K){
                return WindowLedge(K/37.,.38+.04*J)-S*.19*Y;
            },Mid?Slate:Hide);
            M.Rod({-49.,S*70.,55.},{14.,S*69.,59.},2.81,Hide,12);
            M.Rod({-12.,S*69.,58.},{7.,S*69.,71.},1.8,Slate);
            M.Rod({6.,S*69.,71.},{18.,S*69.,72.},.87,Bright);
            M.Ring({31.,S*65.,39.},8.1,.59,Black,24);
            M.Ring({31.,S*64.,39.},6.6,.65,Fabric,24);
            M.Rod({-56.,S*70.,67.},{22.,S*70.,71.},.23,Stitch,6);
            M.Loft({{-61.,18.,19.,36.,V},{-41.,23.,20.,39.,V},{-14.,23.,23.,39.,V},
                {-4.,18.,26.,36.,V}},Fabric,.46,18);
            M.Rod({-52.,V,36.},{-68.,V,94.},6.49,Leather,20,2.71);
            M.Oval({-67.,V,100.},{7.,12.3,12.},Leather,18);
            for(double B:{-1.,1.})
            {
                M.Rod({-49.,V+18.*B,37.},{-64.,V+18.*B,88.},5.,Mid?Hide:Stitch,14,1.12);
                M.Rod({-64.,V+B*18.,88.},{-69.,V+B*7.,103.},4.,Mid?Hide:Stitch,12);
                M.Rod({-52.,V+B*19.,38.},{-9.,V+B*18.,39.},3.9,Leather,14);
                M.Rod({-46.,V+B*17.,40.},{-60.,V+B*17.,86.},.28,Mid?Stitch:Steel,6);
            }
            const auto Insert=[&](double T,double U) {
                const double H=37.5+T*51.35, C=FMath::Lerp(-44.93,-58.42,T);
                return FVector(C+3.11*Sq(U)+1.58*Bell((T-.28)/.21),
                    V+(15.46+1.63*Bell((T-.74)/.18)-2.93*Sq(T))*U,H-1.64*Sq(U));
            };
            M.Patch(19,19,[&](int J,int K){
                return Insert(J/18.,1.-K/9.);
            },Mid?FColor(64,62,62,240):FColor(87,41,46,179));
            for(int Band=0;Band<4;++Band){
                M.Patch(3,19,[&](int J,int K){
                    const double U=K/9.-1.;
                    return Insert(.162+.208*Band+J*.007+.021*Sq(U),U)+.172*X;
                },Leather);
            }
        }
        M.Loft({{-73.,11.,16.,42.},{-32.,12.,17.,45.},{6.,12.,16.,43.},
            {23.,13.,16.,53.},{40.,15.,16.,65.}},Leather,.26,16);
        M.Loft({{-56.,9.,43.,46.},{-40.,11.,44.,48.},{-23.,9.6,42.,46.}},Hide,.43,16);
        for(double S:{-1.,1.})
        {
            M.Rod({-22.,S*10.4,45.},{5.,S*10.6,43.},.56,Steel);
            M.Rod({5.,S*10.6,43.},{21.,S*12.6,53.},.57,Steel);
            for(int K=0;K<5;++K)
                M.Oval({-13.+K*3.5,S*7.9,45.3-K*.28},{1.35,1.66,.64},K==1?Slate:Black,8);
        }
        M.Oval({3.,0.,44.},{6.9,6.1,3.85},Black);
        M.Rod({3.,0.,45.},{2.,0.,55.},1.75,Steel);
        M.Oval({2.,0.,56.},{3.,3.2,3.4},Leather);
        M.Oval({1.35,0.,58.94},{1.68,2.,.45},Steel,10);
        if(!Mid) M.Oval({-14.,3.,45.6},{3.45,3.45,1.55},Steel);
        M.Loft({{26.,63.,61.,75.},{32.,70.,55.,80.},{51.,74.,49.,Mid?80.:85.},
            {D.Cowl+1.,68.,44.,Mid?79.:84.}},Leather,.39,28);
        M.Loft({{22.,12.5,47.,56.},{30.,14.,46.,67.},{39.,16.,46.,69.}},Carbon,.29,18);
        M.Rod({33.,-37.,72.},{6.,-37.,74.},4.59,Black,16);
        M.Rod({28.,-62.,68.},{28.,63.,68.},.72,Steel);
        // Lock the dash cap to the cowl to close the footwell when viewed through glass.
        M.Patch(11,27,[&](int J,int K){
            const double U=K/13.-1.;
            return FMath::Lerp(Skin(D.Cowl,U*.894)-Z*.64,
                FVector(32.,U*69.,Mid?78.8:80.),J/10.);
        },Leather);
        const auto Dial=[&](double X0,double V,double H,double R,bool Gauge){
            const FVector C(X0,V,H);
            M.Rod(C,C+11.*X,R+1.,Black,22);
            M.Rod(C-X*.61,C,R,Steel,24);
            M.Rod(C-X*.82,C-X*.55,R-.44,Screen,24);
            if(Gauge)
            {
                InstrumentScale(M,C-X,R-.74,21,FColor(159,166,167,19));
                M.Line(C-X,C-X+Z*R*.42-Y*R*.52,-X,.29,FColor(166,33,26,19));
            }
            else for(int K=-2;K<=2;++K) M.Line(C-X+K*Z-Y*(R-1.18),C-X+K*Z+Y*(R-1.18),-X,.34,Slate);
        };
        // Navigation cartography follows the actual curvature of each screen.
        // Keep it in the centre stack, away from the live driver's readout.
        const auto Map=[&](double Cy,double Cz,double Scale)
        {
            const auto Point=[&](double U,double V,double Depth){
                const double Y0=Cy+U*Scale;
                const double X0=Mid?21.67:22.23+3.*(1.-Sq((Y0+18.)/35.));
                return FVector(X0-Depth,Y0,Cz+V*Scale);
            };
            const auto Stroke=[&](double U,double V,double A,double B,double W,FColor Tint,double Depth=.08){
                M.Line(Point(U,V,Depth),Point(A,B,Depth),-X,W*Scale,Tint);
            };
            const FColor MapLine(88,96,101,167),Water(40,88,114,142);
            for(int I=0;I<5;++I)
            {
                const double U=-6.3+2.45*I;
                Stroke(U,-3.4,U+2.32,3.7,.085,MapLine);
            }
            for(double V:{-2.03,-.31,1.51,3.31}) Stroke(-6.67,V,6.28,V-.8,.09,MapLine);
            Stroke(2.4,-3.64,3.6,.4,.45,Water,.16);
            Stroke(3.6,.4,6.49,2.4,.46,Water,.16);
            Stroke(-4.9,-2.9,-1.16,-.8,.31,Pixel,.21);
            Stroke(-1.16,-.8,1.3,-.95,.31,Pixel,.22);
            Stroke(1.3,-.95,2.7,2.6,.31,Pixel,.23);
            Stroke(2.7,2.6,5.9,2.4,.31,Pixel,.24);
            Stroke(-1.9,-1.71,-1.16,-.8,.44,Gold,.32);
            Stroke(-1.16,-.8,-.36,-1.57,.44,Gold,.32);
            Stroke(-7.6,-3.62,-7.6,3.66,.11,Slate);
            for(int I=0;I<4;++I) Stroke(-8.51,2.81-1.87*I,-8.,2.81-1.87*I,.35,I==1?Gold:Ice);
        };
        M.Rod({26.,15.,65.},{26.,49.,65.},.34,Stitch,6);
        M.Rod({26.,49.,65.},{28.,63.,66.},.34,Stitch,6);
        M.Rod({28.,17.,69.},{28.,54.,69.},.34,Slate,6);
        if(Mid)
        {
            M.Rod({28.,-51.,80.},{28.,-23.,80.},8.6,Black,20);
            for(double U:{-49.5,-24.5}) Dial(20.4,U,79.,4.83,true);
            for(double U:{-59.,-8.,8.,60.}) {
                // The central vents emerge through the dashboard cap;
                // their cowls and blades are not free-standing cylinders.
                const bool Centre=FMath::Abs(U)<15.;
                const double H=Centre?78.05:75.37;
                M.Loft({{24.71,5.51,H-5.,H+4.9,U},{27.,6.52,H-6.22,H+6.22,U},
                        {39.,6.92,H-6.5,H+2.82,U},{45.,6.44,H-6.91,H-.22,U}},Leather,.8,20);
                Dial(24.31,U,H,4.75,false);
                M.Line({23.17,U-1.52,H},{23.17,U+1.52,H},-X,.47,Steel);
            }
            const FColor MetalSatin(109,113,119,119);
            M.Loft({{39.,4.7,77.65,85.27},{42.,5.5,77.66,86.42},{51.,5.34,77.8,84.4},
                    {57.,3.48,78.9,81.46}},Leather,.89,20);
            Dial(38.83,0.,82.,3.81,true);
            M.Loft({{24.,18.,51.,68.,40.},{26.,27.,48.,68.,43.},{32.,27.,50.,68.,42.}},
                FColor(77,76,73,168),.32,22);
            M.Line({23.86,18.4,65.4},{23.86,57.26,65.4},-X,.31,Stitch);
            M.Line({23.83,19.,61.8},{23.83,56.82,61.8},-X,.31,Black);
            M.Loft({{23.15,4.19,57.4,59.8,43.5},{24.17,4.52,57.1,59.89,43.5}},Black,.4,16);
            M.Rod({22.99,39.8,58.7},{22.99,47.5,58.7},.53,MetalSatin,11,.61);
            M.Patch(4,22,[&](int J,int K){
                const double U=(K/21.)*2.-1.;
                return FVector(21.8+4.8*J,-8.5*U,54.3-.71*J-.6*Sq(U));
            },Hide);
            for(int I=0;I<6;++I)
                M.Oval({24.,-7.2+I*2.88,54.55},{1.07,1.03,.7},I==2?MetalSatin:Black,8);
            M.Loft({{22.,11.,55.,68.},{31.,13.,54.,71.}},Black,.22,24);
            M.Loft({{21.7,9.,57.,67.},{23.,9.,57.,67.}},Screen,.20,22);
            Map(.51,62.,.96);
            for(double V:{-10.1,10.1}) for(int I=0;I<5;++I)
                M.Line({21.91,V-.51,58.+I*2.},{21.91,V+.51,58.+I*2.},-X,.23,Slate);
        }
        else
        {
            // Gently curved, driver-oriented coherent dash; the dynamic
            // gear/RPM display occupies the recess behind the wheel.
            for(int K=0;K<2;++K)
                M.Patch(13,51,[&](int J,int I){
                    const double U=I/25.-1.;
                    return FVector(22.55+3.*(1.-U*U)-K*.28,-18.+U*(36.-K),73.+J*(1.38-K*.14)+K*.86);
                },K?Screen:Black);
            M.Loft({{26.,35.,74.,88.,-18.},{32.,35.,71.,86.,-18.}},Carbon,.24,24);
            Map(3.7,81.43,1.57);
            for(int I=0;I<3;++I){
                const double H=84.6-I*3.55;
                M.Line({25.,-19.,H},{25.,-13.,H},-X,.25,I==1?Gold:Ice);
                M.Line({25.,-19.,H-1.},{25.,-15.,H-1.},-X,.32,Slate);
            }
            M.Line({25.,-21.,75.36},{25.,-21.,87.},-X,.13,Slate);
            PassengerPanel(M,3);
            for(double V:{-58.,-6.,6.,58.}){
                const double Rake=FMath::Abs(V)>50.?(V>0.?1.43:-1.43):0.;
                AirRegister(M,{23.7,V,68.},5.97,2.79,Rake,Rake?Steel:Hide);
            }
            for(double Side:{-1.,1.}) M.Line({23.5,Side*.79,67.64},{23.5,0.,69.21},-X,.217,
                FColor(163,36,29,19));
        }
        for(double V:{-8.,8.}){
            const FVector P(20.8,V,Mid?54.:59.);
            M.Rod(P,P+X*2.4,2.44,Steel,18);
            M.Rod(P-X*.48,P+X*.06,2.22,Black,18);
            InstrumentScale(M,P-X*.57,1.83,12,FColor(136,151,162,19));
        }
        for(double V:{-48.,-37.,-26.})
        {
            // Separated pedal pads, shafts and grip ribs behind the driver's feet.
            const double H=V==-26.?27.:32.;
            M.Rod({55.,V,H-9.},{52.4,V,H+2.1},1.08,Black,8);
            M.Oval({51.7,V,H},{1.2,3.24,V==-26.?5.8:3.5},Steel,16);
            for(int K=-1;K<=1;++K)
                M.Rod({50.52,V-2.6,H+K*1.58},{50.52,V+2.6,H+K*1.58},.26,Black,6);
        }
        for(double S:{-1.,1.})
        {
            const double V=37.*S;
            M.Patch(7,21,[&](int J,int K){
                const double T=J/6.,U=K/10.-1.;
                return FVector(-47.+35.*T,V+15.2*U,39.31+.74*FMath::Sin(T*UE_DOUBLE_PI*.5)-1.36*Sq(U));
            },FColor(Mid?46:35,Mid?45:32,Mid?46:33,237));
            for(int I=0;I<13;++I)
            {
                const double P=I/13.,Q=(I+.56)/13.;
                const auto Seam=[&](double T){
                    return FVector(-48.+37.*T,V+13.*S,39.74+.65*FMath::Sin(T*UE_DOUBLE_PI*.5));
                };
                M.Rod(Seam(P),Seam(Q),.145,Stitch,6);
            }
        }
        const FVector Arm(D.Brow-3.,0.,D.Height-6.5);
        M.Rod(Arm,Arm+X*7.-Z*8.,1.06,Black);
        M.Oval(Arm+X*7.-Z*8.,{1.97,12.5,3.58},Black);
        M.Oval(Arm+X*6.-Z*8.,{1.36,11.67,3.01},Steel);
        M.Oval({-38.,-37.,64.},{12.,18.,27.},Fabric);
        M.Rod({-42.,-37.,82.},{-42.,-37.,97.},6.,Hide);
        M.Rod({-43.,-52.,86.},{-26.,-25.,48.},2.5,Black,9,.4);
        for(double S:{-1.,1.}){
            M.Rod({-36.,-37.+S*15.,78.},{-16.,-37.+S*20.,62.},5.5,Fabric,12);
            M.Rod({-39.,-37.+S*8.,44.},{5.,-37.+S*10.,53.},8.,Fabric,12);
            M.Rod({5.,-37.+S*10.,53.},{45.,-37.+S*9.,24.},6.3,Fabric,10);
            M.Oval({47.,-37.+S*9.,24.},{10.,5.,5.},Black,10);
        }
    }
    void Build(){ Shell(); Canopy(); Fascia(true); Fascia(false); Cabin(); }
};


FMesh NewSteering(int32 Family)
{
    const bool Mid=Family==4;
    FMesh M;
    M.Skin(49,12,[&](int J,double V){
        const double A=J*UE_DOUBLE_PI/24., R=16.42+1.72*FMath::Cos(V);
        return FVector(1.78*FMath::Sin(V),R*FMath::Cos(A),
            Mid ? R*FMath::Sin(A):FMath::Max(-14.1+1.72*FMath::Cos(V),R*FMath::Sin(A)));
    },Mid?Fabric:Black,false);
    if(!Mid) M.Rod({0.,-1.,16.44},{0.,1.,16.44},1.81,Ruby,12);
    M.Oval({0.,0.,0.},{3.67,6.33,6.1},Hide,18);
    M.Rod({-3.4,0.,0.},{-3.88,0.,0.},2.81,Black,18);
    for(double S:{-1.,1.})
    {
        M.Rod({0.,S*4.,0.},{0.,S*16.,1.},Mid?1.52:2.43,Black,10);
        M.Rod({-1.,S*4.,-2.},{-1.,S*14.,-1.6},.51,Steel);
        M.Rod({0.,S*2.,-4.},{0.,S*3.,Mid?-16.:-14.},1.31,Steel,10);
        M.Rod({-.9,S*1.85,-4.4},{-.9,S*2.6,Mid?-15.8:-13.9},.75,Black,8);
        for(int K=0;K<3;++K) M.Oval({-2.4,S*(7.+2.*K),.48},{.5,.68,.72},Steel,8);
        M.Oval({-.9,S*16.,0.},{4.4,3.3,5.2},Fabric,12);
        M.Oval({-2.,S*13.5,2.},{2.2,2.,2.7},Hide,10);
    }
    return M;
}
