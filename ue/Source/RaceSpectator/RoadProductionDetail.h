// Original production hardware, included inside RoadArt. All distances in cm.
// Surfaces stay in car-local space; only the brake insert is switched at runtime.
#pragma once

// Sample the superellipse on rays from the tile centre. Signed powers
// of sin/cos put a long, nearly straight chord over the middle of a
// curved lamp (most visible on the S650). Use the same rays on both
// sides of the seal, including the transparent cover.
inline FVector2D ApertureRay(double U,double V,double Power)
{
    const double N=2./Power;
    const double R=FMath::Pow(FMath::Pow(FMath::Abs(U),N)+FMath::Pow(FMath::Abs(V),N),-1./N);
    return FVector2D(U*R,V*R);
}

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
        // The split annulus and shallow collimator flutes are unlit
        // reflectors. Keep the dark optical core even in direct sunshine.
        for(int I=0;I<12;++I) {
            Reflectors.Patch(3,2,[&](int J,int K) {
                const int At=2*I+K;
                return Point(At,.694+.049*J,-.147+.031*J+.047*K);
            },FColor(186,193,198,124));
        }
        M.Patch(3,24,[&](int J,int K) {
            return Point(K,.94-.031*J,.053+.008*J);
        },FColor(185,188,194,119),true);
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
    void Lens(bool Rear,FVector Out,Profile Rim,double Power,double Seat,double Bow,int Count)
    {
        auto& Cover=Rear?Garnet:Polycarbonate;
        const auto Point=[&](double U,double V,double R){
            return Rim(R*U,R*V)+Out*(Bow*(1.-Sq(R))-Seat);
        };
        const double Winding=FVector::DotProduct(Out,FVector::CrossProduct(
            Rim(.5,0.)-Rim(-.5,0.),Rim(0.,.5)-Rim(0.,-.5)))<0.?-1.:1.;
        const int First=Cover.P.Num();
        const FColor Tint=Rear?FColor(105,43,51,64):Ice;
        Cover.Patch(8,Count,[&](int J,int K){
            const double T=Winding*2.*UE_DOUBLE_PI*K/Count;
            const auto UV=ApertureRay(FMath::Cos(T),FMath::Sin(T),Power);
            return Point(UV.X,UV.Y,1.-J/8.);
        },Tint,true);
        const int Centre=Cover.P.Num();
        Cover.Vertex(Point(0.,0.,0.),Out,Tint);
        for(int K=0;K<Count;++K)
            Cover.Tri(Centre,First+7*Count+K,First+7*Count+(K+1)%Count);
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
    const int Facets=Id==3?112:32;
    const double Power=Round?.83:Id==3?.59:.65;
    const auto Circ=[&](int K,double Radius,double Depth){
        const double T=-S*2.*UE_DOUBLE_PI*K/Facets;
        double U=Radius*FMesh::Round(FMath::Cos(T),Power);
        const double V=Radius*FMesh::Round(FMath::Sin(T),Power);
        // The G87's narrow inboard wing is a continuation of the cap.
        // Fade back into the stock section before the rear rim or the
        // forward crown, so it cannot cut across the reflective insert.
        if(Id==3 && U<-.38)
        {
            const double Span=.54*Ease((Depth+2.95)/4.29)*Ease((5.76-Depth)/3.1);
            U-=Span*Ease((-U-.38)/.38)*Bell((V-.51)/.153);
        }
        return At(U,V,Depth);
    };
    M.Loft({{Anchor.X-6.,1.9,Anchor.Z-2.9,Anchor.Z+.6,Anchor.Y-.95*S},
            {Anchor.X,3.3,Anchor.Z-3.4,Anchor.Z+2.1,Anchor.Y-.25*S},
            {Anchor.X+5.9,1.3,Anchor.Z-2.,Anchor.Z+1.5,Anchor.Y-1.13*S}},Black,.58,10);
    if(Id==3)
    {
        // A broad foot blends into the underside, not a post ending
        // halfway up the cap. Both ends finish inside their sockets.
        M.Skin(5,20,[&](int J,double Angle){
            const double DY[]={-.9,3.5,8.1,12.4,16.2};
            const double DX[]={-.4,-1.7,-3.4,-4.7,-5.6};
            const double Lift[]={-.5,1.62,2.62,4.14,6.85};
            const double B[]={4.22,4.55,3.87,3.02,1.54};
            const double A[]={1.36,1.22,1.55,2.09,1.12};
            return Anchor+FVector(DX[J]+B[J]*FMesh::Round(FMath::Cos(Angle),.68),
                S*DY[J],Lift[J]+A[J]*FMesh::Round(FMath::Sin(Angle),.73));
        },Black);
    }
    else M.Rod(Anchor-.7*S*Y,At(-.57,-.49,1.4),2.29,Black,10,.81);
    const double CapR[]={.96,1.,.991,.88,.67,.39,.05};
    const double CapD[]={-2.95,-1.86,.55,2.76,4.58,5.57,5.94};
    const FColor Shell=Id==1||Id==3?Black:Paint, Silver(84,108,127,118);
    const auto Seal=[&](FVector Point,FVector Normal,FColor Tint){
        const int32 End=M.P.Num();
        M.Vertex(Point,Normal,Tint);
        for(int K=0;K<Facets;++K)
            M.Tri(End,End-Facets+K,End-Facets+(K+1)%Facets);
    };
    M.Patch(7,Facets,[&](int J,int K){
        return Circ(-K,CapR[J],CapD[J]);
    },Shell,true);
    Seal(Origin+X*5.951,X,Shell);
    M.Patch(5,Facets,[&](int J,int K){
        const double Radius[]={.96,.952,.902,.862,.824};
        const double Bias[]={-2.95,-3.52,-3.86,-3.82,-3.24};
        return Circ(K,Radius[J],Bias[J]);
    },Black,true);
    M.Patch(5,Facets,[&](int J,int K){
        // Use exactly the last ring of the bezel as the glass edge.
        const double R=.824-.196*J;
        return Circ(K,R,-3.50+.26*Sq(R/.824));
    },Silver,true);
    Seal(Origin-X*3.50,(-X-.258*S*Y).GetSafeNormal(),Silver);
    if(Id==3)
    {
        // Intersect the same superellipse sections on the painted side
        // for a swept horizontal repeater, not a stripe around the glass.
        M.Patch(5,26,[&](int J,int K){
            const int Section=S>0.?K:25-K;
            const double V=-.157+.047*(J-2);
            const double Offset=(J==0||J==4||Section==0||Section==25)?-.085:.036;
            const double N=2./Power;
            if(Section>=1 && Section<=21)
            {
                const double U=FMath::Pow(FMath::Pow(CapR[5],N)-FMath::Pow(-V,N),1./N)*((Section-11)/10.);
                const double R=FMath::Pow(FMath::Pow(FMath::Abs(U),N)+FMath::Pow(-V,N),1./N);
                return At(U,V,FMath::Lerp(CapD[5],CapD[6],(CapR[5]-R)/(CapR[5]-CapR[6]))+Offset);
            }
            const int B=Section?26-Section:4;
            const double U=FMath::Pow(FMath::Pow(CapR[B],N)-FMath::Pow(-V,N),1./N);
            return At(Section?U:-U,V,CapD[B])+Offset*(X+Y*(Section?.82:-.82)*S);
        },FColor(108,119,127,95));
    }
    else if(Id!=2) M.Patch(3,12,[&](int J,int K){
        const double T=.20+.17*J;
        const int Arc=S>0.?K:-K;
        return FMath::Lerp(Circ(Arc,1.,-1.86),Circ(Arc,.991,.55),T)+Y*S*.046;
    },FColor(108,119,127,95));
}

// One continuously rolled dashboard skin, from the kick panel to the actual
// windscreen landing. The outboard ends turn down behind the door sills.
// A second loft on top leaves its flat closing faces visible to the passenger.
template<typename FFoot>
inline void DashboardPad(FMesh& M,int Family,FColor Cover,FFoot Foot)
{
    const auto Cubic=[](FVector A,FVector B,FVector C,FVector D,double T){
        const double R=1.-T;
        return A*(R*R*R)+B*(3.*T*R*R)+C*(3.*R*T*T)+D*(T*T*T);
    };
    const auto Skin=[&](double T,double U){
        const double Side=Ease((FMath::Abs(U)-.76)/.24);
        const double X0=26.54+3.07*Sq(U)+.58*Side;
        const double Top=Family==4?78.65:Family==3?81.23:Family==2?82.17:Family==1?80.91:81.39;
        const double Height=Top-.84*Sq(U)-3.08*Side;
        const FVector Face(X0,69.6*U,Family>=3?68.3:69.87);
        if(T<1.)
            return Cubic({59.4,69.6*U,50.4},{32.6,69.6*U,52.6},Face-9.*Z,Face,T);
        const FVector Shelf(39.6+Sq(U),69.6*U,Height);
        const FVector Tangent(31.9+2.4*Sq(U),69.6*U,Height);
        if(T<2.)
            return Cubic(Face,{X0,Face.Y,Height-.93},Tangent,Shelf,T-1.);
        const FVector Landing=Foot(U);
        return Cubic(Shelf,Shelf+(Shelf-Tangent)*.55,FMath::Lerp(Shelf,Landing,.66),Landing,T-2.);
    };
    M.Patch(31,65,[&](int J,int K){return Skin(J*.1,1.-K/32.);},Cover);
    // A fine sewn return follows the two radii of the upper bolster.
    // The seam turns down at the outboard end, where the pad meets the door.
    const auto Stitch=[&](double T,double Extra) {
        const double U=.128+.779*T, W=Family==3?1.329:Family==4?1.462:Family==2?1.47:1.379;
        const double H=W+Extra-.142*Sq(T)+.029*FMath::Sin(UE_DOUBLE_PI*T);
        return Skin(H,U)+FVector(-.076,0.,.127);
    };
    for(int I=0;I<72;++I){
        M.Line(Stitch(I/72.,0.),Stitch((I+1.)/72.,0.),-X+Z,.219,FColor(19,21,24,203));
        const FColor Thread=Family==2||Family==4?FColor(152,49,47,210):FColor(117,123,126,202);
        M.Line(Stitch(I/72.,.032),Stitch((I+.621)/72.,.032),-X+Z,.114,Thread);
    }
    // Visible slots in the side demister, anchored on the actual cowl
    // (not a horizontal plane that would intersect the windscreen).
    for(double S:{-1.,1.}) {
        const auto Grille=[&](double W,double T) {
            const double U=S*(.742+.124*W-.025*T);
            return Skin(2.308+.373*T,U)+Z*.13;
        };
        M.Patch(5,14,[&](int J,int K){return Grille(K/13.,J/4.);},Inlet);
        for(int K=1;K<10;++K) M.Line(Grille(K/10.,.033)+Z*.044,
            Grille(K/10.,.967)+Z*.044,Z,.214,FColor(68,72,78,192));
    }
    if(Family<3)
    {
        for(double S:{-1.,1.})
            M.Patch(2,25,[&](int J,int K){
                const double U=S*(.12+.62*K/24.);
                return Skin(2.79+.053*J,U)+Z*.134;
            },Black);
    }
    else if(Family==3)
    {
        // Single shallow brushed rail from beneath the curved display
        // into the outer register. It follows the pad rather than floating
        // on a straight centreline that cuts in and out of the bolster.
        M.Patch(6,41,[&](int J,int K){
            const double Q=K/40.;
            const double Blend=Ease(Q/.21);
            const double T=.968+.066*Blend+J*(.014+.025*Blend);
            const double Inset[]={-.21,.25,.38,.34,.24,-.18};
            return Skin(T,(55.6-70.8*Q)/69.6)-Inset[J]*X;
        },FColor(78,82,93,134));
    }
    else
    {
        // The 982 seam curls down the inboard return of the glove box.
        for(int I=0;I<58;++I)
        {
            const auto Thread=[&](double T){
                return Skin(1.075-.146*Sq(1.-Ease(T/.095)),
                    (13.43+48.8*T)/69.6)-X*.108;
            };
            M.Line(Thread(I/58.),Thread((I+.73)/58.),-X,.107,FColor(151,48,46,181));
        }
    }
}

inline void AirRegister(FMesh& M,FVector C,double W,double H,double Slope,FColor Edge,double Taper=0.)
{
    // Inner/outer lip and actual recessed vanes instead of a solid silver block.
    constexpr int Sides=36;
    const auto Lip=[&](int K,double Depth,double Radius){
        const double T=-K*UE_DOUBLE_PI/18.;
        const double A=FMesh::Round(FMath::Cos(T),.36), B=FMesh::Round(FMath::Sin(T),.36);
        return C+FVector(Depth,(A*W*(1.-Taper*B)+Slope*B)*Radius,B*H*Radius);
    };
    // Continue the surround into the pad instead of exposing the squared
    // end of a second, wider air box. The Z's centre vents sit higher.
    M.Patch(6,Sides,[&](int J,int K){
        const double T=1.-J/5.;
        return Lip(K,2.8+11.8*T,1.+.032*Ease(T))-Z*Sq(T)*(C.Z>80.?4.38:1.08);
    },Hide,true);
    M.Patch(5,Sides,[&](int J,int K){
        const double D[]={2.8,.29,0.,.16,1.34}, R[]={1.,1.,.94,.852,.83};
        return Lip(K,D[J],R[J]);
    },Edge,true);
    const int32 Base=M.P.Num();
    M.Vertex(C+1.41*X,-X,Inlet);
    for(int K=0;K<Sides;++K) M.Vertex(Lip(K,1.34,.83),-X,Inlet);
    for(int K=0;K<Sides;++K) M.Tri(Base,Base+1+K,Base+1+(K+1)%Sides);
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

// A separate high-level stop emitter, following the backlight instead
// of stretching an emissive rectangle between the left and right lamps.
// T is the height on the pane, Width its normalized half-span.
template<class Pane>
inline void RearStop(FMesh& M,FMesh& Stop,Pane Wind,double T,double Width)
{
    const auto Strip=[&](FMesh& Part,double Half,double Height,double Depth,FColor Colour) {
        Part.Patch(4,31,[&](int J,int K){
            const double U=1.-K/15.;
            return Wind(T+(J/1.5-1.)*Height*(1.-.128*Sq(U)),U*Half)
                +Depth*(X-Z);
        },Colour);
    };
    Strip(M,Width+.021,.029,.61,Black);
    Strip(M,Width,.016,.37,FColor(83,8,12,136));
    Strip(Stop,Width-.004,.013,.294,Hot);
}
