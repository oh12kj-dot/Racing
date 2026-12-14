// Original production hardware, included inside RoadArt. All distances in cm.
// Surfaces stay in car-local space; only the brake insert is switched at runtime.
#pragma once

struct FOpticalHardware
{
    FMesh Polycarbonate, Garnet, Reflectors;

    // The bucket, trim ring and the curved front element have different
    // finishes. Use the local optical axis, NOT the world X axis: the rear
    // of the lower coupe's front lens is nearly horizontal in profile.
    void Projector(FMesh& M,FVector C,FVector Axis,double Radius)
    {
        const FVector A=Axis.GetSafeNormal();
        const FVector Side=FVector::CrossProduct(A,FMath::Abs(A.Z)>.9?X:Z).GetSafeNormal();
        const FVector Up=FVector::CrossProduct(A,Side);
        const auto Point=[&](int K,double R,double D){
            const double T=2.*UE_DOUBLE_PI*K/24.;
            return C+Radius*(A*D+R*(Side*FMath::Cos(T)+Up*FMath::Sin(T)));
        };
        M.Patch(3,24,[&](int J,int K){
            const double R[]={1.05,1.11,1.04},D[]={-.86,-.086,0.};
            return Point(K,R[J],D[J]);
        },Black,true);
        Reflectors.Patch(5,24,[&](int J,int K){
            const double R[]={1.04,.98,.862,.821,.62},D[]={0.,.046,.026,-.102,-.31};
            return Point(K,R[J],D[J]);
        },Steel,true);
        M.Patch(2,24,[&](int J,int K){
            return Point(K,J?.54:.77,J?-.26:-.12);
        },Inlet,true);
        const int Edge=M.P.Num();
        M.Patch(6,24,[&](int J,int K){
            const double R=.617-.112*J;
            return Point(K,R,.094-.363*Sq(R/.617));
        },FColor(55,80,103,47),true);
        const int Centre=M.P.Num();
        M.Vertex(C+.094*Radius*A,A,FColor(55,80,103,47));
        for(int K=0;K<24;++K)
            M.Tri(Centre,Edge+120+K,Edge+120+(K+1)%24);
    }

    // A fan drawn straight from the rim to the centre used to bury the
    // LEDs in some viewing directions. Sample the compound curve out to
    // its gasket, ending at a small, non-degenerate central disk.
    template<class Profile>
    void Lens(bool Rear,FVector Out,Profile Rim,double Power,double Seat,double Bow)
    {
        auto& Cover=Rear?Garnet:Polycarbonate;
        const auto Point=[&](double U,double V,double R){
            return Rim(R*U,R*V)+Out*(Bow*(1.-Sq(R))-Seat);
        };
        const double Winding=FVector::DotProduct(Out,FVector::CrossProduct(
            Rim(.5,0.)-Rim(-.5,0.),Rim(0.,.5)-Rim(0.,-.5)))<0.?-1.:1.;
        const int First=Cover.P.Num();
        const FColor Tint=Rear?FColor(105,43,51,64):Ice;
        Cover.Patch(8,64,[&](int J,int K){
            const double T=Winding*2.*UE_DOUBLE_PI*K/64.;
            return Point(FMesh::Round(FMath::Cos(T),Power),FMesh::Round(FMath::Sin(T),Power),1.-J/8.);
        },Tint,true);
        const int Centre=Cover.P.Num();
        Cover.Vertex(Point(0.,0.,0.),Out,Tint);
        for(int K=0;K<64;++K)
            Cover.Tri(Centre,First+7*64+K,First+7*64+(K+1)%64);
    }
};

// The side mirrors have a leading shell, an elastomeric step, a narrow
// lower plinth and a lightly crowned mirror in the aft aperture. The glass
// is just a shaded surface, not a scene-capture camera.
inline void MirrorAssembly(FMesh& M,int Id,FVector Anchor,double S,FColor Paint)
{
    const bool Round=Id==4;
    const double W=Id==2?10.8:Round?9.65:10.15,H=Id==3?5.73:Round?5.55:5.15;
    const FVector Origin=Anchor+FVector(Id==3?-4.4:-6.6,S*(Id==2?11.9:10.45),Round?9.9:9.4);
    const auto At=[&](double U,double V,double D){
        const double Edge=U*.5+.5;
        return Origin+FVector(D-2.62*U,S*W*U,H*(V*(1.05-.169*Sq(Edge))+.153*U));
    };
    const auto Circ=[&](int K,double Radius,double Depth){
        const double T=-S*2.*UE_DOUBLE_PI*K/32.;
        const double Power=Round?.83:Id==3?.59:.65;
        return At(Radius*FMesh::Round(FMath::Cos(T),Power),
                  Radius*FMesh::Round(FMath::Sin(T),Power),Depth);
    };
    M.Loft({{Anchor.X-6.,1.9,Anchor.Z-2.9,Anchor.Z+.6,Anchor.Y-.95*S},
            {Anchor.X,3.3,Anchor.Z-3.4,Anchor.Z+2.1,Anchor.Y-.25*S},
            {Anchor.X+5.9,1.3,Anchor.Z-2.,Anchor.Z+1.5,Anchor.Y-1.13*S}},Black,.58,10);
    M.Rod(Anchor-.7*S*Y,At(-.57,-.49,1.4),2.29,Black,10,.81);
    M.Patch(7,32,[&](int J,int K){
        const double Radius[]={.96,1.,.991,.88,.67,.39,.05};
        const double Bias[]={-2.95,-1.86,.55,2.76,4.58,5.57,5.94};
        return Circ(K,Radius[J],Bias[J]);
    },Id==1||Id==3?Black:Paint,true);
    M.Patch(5,32,[&](int J,int K){
        const double Radius[]={.96,.952,.902,.862,.824};
        const double Bias[]={-2.95,-3.52,-3.86,-3.82,-3.24};
        return Circ(K,Radius[J],Bias[J]);
    },Black,true);
    M.Patch(5,32,[&](int J,int K){
        const double R=.829-.196*J;
        return Circ(K,R,-3.50+.32*Sq(R/.829));
    },FColor(84,108,127,118),true);
    // Small centre seals on both closed faces, not a bulb protruding
    // through the back of the housing.
    M.Rod(Origin+X*5.74,Origin+X*5.96,.58,Id==1||Id==3?Black:Paint,10);
    M.Rod(Origin-X*3.17,Origin-X*3.51,.54,FColor(84,108,127,118),10);
    if(Id==3)
        M.Rod(At(-.25,.9,.17),At(-1.24,1.28,2.5),.86,Black,8);
    if(Id!=2) M.Patch(3,12,[&](int J,int K){
        const double T=.20+.17*J;
        return FMath::Lerp(Circ(K,1.,-1.86),Circ(K,.991,.55),T)+Y*S*.046;
    },FColor(108,119,127,95));
}

// Keep the console information panels entirely separate from the live
// driver display. These marks are bezel hardware, not synthetic telemetry.
inline void AirRegister(FMesh& M,FVector C,double W,double H,double Slope,FColor Edge)
{
    // Inner/outer lip and actual recessed vanes instead of a solid silver block.
    M.Patch(5,36,[&](int J,int K){
        const double T=K*UE_DOUBLE_PI/18.;
        const double A=FMesh::Round(FMath::Cos(T),.36), B=FMesh::Round(FMath::Sin(T),.36);
        const double D[]={2.8,.29,0.,.16,1.34}, R[]={1.,1.,.94,.852,.83};
        return C+FVector(D[J],(A*W+Slope*B)*R[J],B*H*R[J]);
    },Edge,true);
    M.Loft({{C.X+1.24,W+.2,C.Z-H*.94,C.Z+H*.94,C.Y},
            {C.X+5.51,W+.36,C.Z-H,C.Z+H,C.Y}},Inlet,.29,18);
    for(int I=-1;I<=1;++I){
        const FVector P=C+FVector(.72,I*.474*Slope,I*.472*H);
        M.Patch(3,7,[&](int J,int K){
            return P+FVector(J==1?-.08:.38,(K/3.-1.)*W*.775,(J-1)*.193);
        },I?FColor(81,85,88,140):FColor(144,148,154,125));
    }
    M.Loft({{C.X-.21,1.12,C.Z-.32,C.Z+.34,C.Y},
            {C.X+.91,1.43,C.Z-.43,C.Z+.42,C.Y}},Steel,.31,10);
}

// Tick plates share a machining method, but their scale, rim and positions
// come from each fascia. Do not obstruct the changing recorded gear and revs.
inline void InstrumentScale(FMesh& M,FVector C,double Radius,int Count,FColor Mark)
{
    for(int I=0;I<=Count;++I) {
        const double T=UE_DOUBLE_PI*(-.73+1.46*I/Count);
        const FVector Ray=Y*FMath::Sin(T)+Z*FMath::Cos(T);
        M.Line(C+Ray*Radius,C+Ray*(Radius*(I%3?.895:.774)),-X,
            I%3?.109:.179,I>Count-4?FColor(184,48,34,19):Mark);
    }
}

inline void PassengerPanel(FMesh& M,int Family)
{
    // A fitted passenger fascia runs under the vent, ending at the door.
    // Wide aluminium return on A90, blue sewn knee roll on the Z,
    // dark textured shelf on S650 and a tapered door reveal on the G87.
    const bool M2=Family==3, Zed=Family==1, A90=Family==0;
    const FColor Cover=Zed?FColor(47,80,124,176):M2?FColor(62,63,69,202):
        A90?FColor(86,90,97,180):FColor(75,78,85,215);
    const double Start=M2?15.4:Zed?11.9:14.3;
    const auto Skin=[&](double T,double V){
        const double U=FMath::Lerp(Start,64.,T);
        const double H=(Zed?66.32:M2?63.6:A90?71.92:65.4)+(Zed?2.3:1.32)*Ease(T);
        return FVector(23.96+3.35*Sq(T)+1.23*Sq(1.-V)-.568*FMath::Sin(UE_DOUBLE_PI*V),
            U,H-(A90?16.63:Zed?10.6:13.08)*(1.-V)-1.03*Sq(2.*T-1.));
    };
    M.Patch(12,32,[&](int J,int K){return Skin(1.-K/31.,J/11.);},Cover);
    for(double E:{0.,1.}) {
        M.Patch(4,32,[&](int J,int K){return Skin(K/31.,E)+X*(J*2.2);},Hide);
        M.Patch(4,12,[&](int J,int K){return Skin(E,K/11.)+X*(J*2.2);},Hide);
    }
    const FColor Stitch=M2?FColor(170,43,44,189):Zed?FColor(83,129,179,180):FColor(126,129,131,191);
    for(int K=0;K<43;++K)
        M.Line(Skin(K/43.,.924)-X*.094,Skin((K+.62)/43.,.924)-X*.094,-X,.102,Stitch);
    M.Patch(2,32,[&](int J,int K){return Skin(K/31.,.661+J*.023)-X*.132;},Black);
    M.Patch(5,17,[&](int J,int K){
        return Skin(.443+.224*K/16.,.618+.053*J)-X*(.148+.62*FMath::Sin(J*UE_DOUBLE_PI/4.));
    },M2?Hide:Black);
    M.Line(Skin(.47,.72)-X*.883,Skin(.63,.72)-X*.883,-X,.34,M2?Steel:Hide);
}

// Frit is an opaque ceramic print beneath the glass near the bonding
// flange; the driver still has an unobstructed clear area in the middle.
template<class Surface>
void BondedGlassMask(FMesh& M,Surface Wind,double Sign,double Upper,double Lower)
{
    const FColor Mask(16,20,24,176);
    for(double Side:{-1.,1.})
    {
        M.Patch(4,37,[&](int J,int K){
            const double U=K/18.-1., Bend=.033*Sq(Sq(Sq(U)));
            const double T=(J/3.)*(Side<0.?Lower+Bend:Upper+Bend);
            return Wind(Side<0.?T:1.-T,U)-Z*.118-X*(.096*Sign);
        },Mask);
        M.Patch(21,3,[&](int J,int K){
            return Wind(J/20.,Side*(1.-.013*K))-Z*.118-X*(.096*Sign);
        },Mask);
    }
}
