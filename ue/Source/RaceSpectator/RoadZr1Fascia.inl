// C8 ZR1 ZTK. Positive X is forward (cm). These curves describe the exterior
// press; the recess and the carbon vane are real, separate surfaces within it.
static double ZrPressRun(double Q)
{
    // C1 nearly linear draw with zero slope at each end. There is no
    // deformation at or behind the foremost wheel-opening return.
    const double T=Sat((Q-171.8)/(231.7-171.8)), B=.105;
    if(T<B) return T*T/(2.*B*(1.-B));
    if(T>1.-B) return 1.-Sq(1.-T)/(2.*B*(1.-B));
    return (T-.5*B)/(1.-B);
}
static double ZrFaceDraw(double A,double V)
{
    // An outer radiator shoulder sweeps back, not straight across like a
    // rectangular end cap. Lower cheek projects ahead of the upper corner.
    const double DieA=A-Sq(FMath::Max(0.,A-.88))/.24;
    const double Sweep=50.7*FMath::Pow(DieA,1.45);
    const double Lower=(3.0+6.5*Bell((A-.425)/.202))*(1.-Ease((V-.17)/.62));
    // Below the brow the radiator sidewall advances at the knee. The shallow
    // recessed upper shoulder is distinct from the round bottom-corner return.
    const double Knee=4.0*Bell((V-.645)/.110)*Ease((A-.66)/.25)
                    -1.48*Bell((V-.817)/.105)*Ease((A-.73)/.165);
    return Sweep-Lower-Knee;
}
static double ZrBrowV(double U)
{
    const double A=FMath::Min(1.,FMath::Abs(U)/.915);
    return .668+.170*FMath::Pow(A,1.25)-.023*Ease((FMath::Abs(U)-.76)/.145);
}
static double ZrFloorV(double U)
{
    const double A=FMath::Abs(U);
    return .147+.047*Ease((A-.33)/.46)-.043*Bell((A-.435)/.117);
}
// Half-width of the open throat at each height; restrained corner radii
// belong to the same outline, not to three independent rounded windows.
static double ZrPortU(double T)
{
    // True boundary stays almost vertically over its lower lip in front view;
    // the old large lower-radius inset produced a false outward splay.
    return .940-.049*Ease(T)-.022*(1.-Ease(T/.095))
         +.010*Ease((T-.78)/.14)+.004*Ease((T-.94)/.06);
}
// Coordinate the actual press, duct mouth and paint across the upper outboard die.
// Four adjustments were estimated jointly from the three construction photographs;
// near/far shoulder points in the separate grazing-light photograph are not fit.
static FVector ZrShoulderDie(double Q,double U,double V)
{
    const double W=FMath::Abs(U);
    if(Q<=219. || W<.80 || V<.54 || V>.94) return FVector(0.,0.,0.);
    const double T=(V-ZrFloorV(W))/(ZrBrowV(W)-ZrFloorV(W));
    const double P=ZrPortU(Sat(T)), H=(W-P)/(1.-P), R=ZrCheekSplit(T);
    const double WT=Ease((T-.62)/.17)*(1.-Ease((T-1.052)/.14));
    const double WH=Ease((H+.78)/.78)*(1.-Ease((H-R)/(1.-R)));
    const double S=Ease(H/R), K=Ease((T-.79)/.21);
    // Unit: centimetres; Y outward here, reflected on the opposite flank.
    const FVector D(.75,.33,.33), C(.24,.10,.53), A(1.,-.26,-.95), B(-.34,-.01,-.02);
    const FVector At=(D*(1.-S)+C*S)*(1.-K)+(A*(1.-S)+B*S)*K;
    const double Weight=Ease((Q-219.)/12.7)*WT*WH;
    return FVector(At.X,FMath::Sign(U)*At.Y,At.Z)*Weight;
}
// Same-car painted/black rail profiles at six heights in three views.
// The first shoulder die matched its extrema but dished the middle wall
// backwards 3-4 cm. Fair the entire sidewall into the arch/side press,
// not only its visible lip. Positive Y below means towards vehicle centre.
struct FZrSideDraw { double X,Forward,In; };
static FVector ZrSideReturn(double Q,double U,double V)
{
    const double A=FMath::Abs(U);
    if(Q<=173.6 || A<=.74) return FVector(0.,0.,0.);
    const double T=(V-ZrFloorV(A))/(ZrBrowV(A)-ZrFloorV(A));
    if(T<=0. || T>=.75) return FVector(0.,0.,0.);
    constexpr FZrSideDraw Stations[]={{0.,0.,0.},{.14,2.49,.12},
        {.30,3.42,.34},{.50,3.81,.34},{.65,1.28,.12},{.75,0.,0.},{1.,0.,0.}};
    const BodyBuck::TStation<FZrSideDraw> P(Stations,UE_ARRAY_COUNT(Stations),T);
    const double W=Ease((Q-173.6)/(231.7-173.6))*Ease((A-.74)/.14);
    return FVector(P.Read(&FZrSideDraw::Forward),-FMath::Sign(U)*P.Read(&FZrSideDraw::In),0.)*W;
}
FVector ZrMouth(double A,double T) const
{
    const double U=A*ZrPortU(T);
    return Skin(Nose,U,FMath::Lerp(ZrFloorV(U),ZrBrowV(U),T));
}
// The outer radiator quarter is a real stamped shelf, not a painted triangular highlight.
static double ZrCheekSplit(double T)
{
    return FMath::Lerp(.285,.60,Sat((T-.79)/.21));
}
FVector ZrCheekSkin(double S,double T,double A) const
{
    const double Lo=ZrPortU(FMath::Min(T,1.)), U=FMath::Lerp(Lo,1.,A);
    const double V0=ZrFloorV(U), V1=ZrBrowV(U), R=ZrCheekSplit(T);
    // Coincident ring boundaries keep the pressed flank welded to the intake, deck and side.
    const double Across=A<R?A/R:(1.-A)/(1.-R);
    const double Crown=T<=1.?Sat((T-.79)/.21):1.-Ease((T-1.)/.38);
    const double V=(T<=1.?FMath::Lerp(V0,V1,T):FMath::Lerp(V1,1.,T-1.))
                   +.026*Crown*Across;
    const double Well=T<.79?Ease((T-.64)/.15):1.-Sat((T-.79)/.21);
    return Skin(Nose,S*U,V)-X*(2.75*FMath::Max(0.,Well)*Across);
}
void ZrCheekPress(double S)
{
    // Split one connected sheet at the die lines. Shared positions and separate
    // normals reveal the folded face in changing light, without a floating plate.
    constexpr double Rings[]={0.,.64,.79,1.,1.38,2.};
    for(int32 B=0;B<5;++B) for(int32 C=0;C<2;++C){
        const double T0=Rings[B],T1=Rings[B+1];
        const int32 Rows=FMath::Max(3,1+FMath::CeilToInt((T1-T0)*23));
        M.Patch(Rows,7,[&](int32 J,int32 K){
            const double T=FMath::Lerp(T0,T1,J/double(Rows-1)), R=ZrCheekSplit(T);
            const double H=(S>0.?K:6-K)/6.;
            return ZrCheekSkin(S,T,C==0?H*R:FMath::Lerp(R,1.,H));
        },Paint);
    }
}
FVector ZrImpactBlock(double A,double T) const
{
    const double W=1.-Ease((FMath::Abs(A)-.447)/.237);
    const double RootH=1.-.135*(.57+.43*Ease((.76-FMath::Abs(A))/.30));
    const FVector Upper=ZrMouth(A,RootH)-X*1.05;
    const double Fold=1.-Ease((FMath::Abs(A)-.48)/.20);
    return Upper-X*(W*(5.20*T+1.1*T*T)+T*.1)-Z*(W*(7.95*T+1.15*T*T))
           -X*(.125*Fold*FMath::Sin(UE_DOUBLE_PI*T));
}
FVector ZrCrossVane(double A,double Theta) const
{
    // Recess to the measured impact block at centre; keep each outboard
    // fin tip on its existing vane at the measured longitudinal station.
    const double H=.44+.23*Sq(A);
    const double Return=7.8*(1.-Ease((FMath::Abs(A)-.28)/.324));
    return ZrMouth(A,H)-X*(Return+2.95+2.65*FMath::Cos(Theta))
         +Z*(.76*FMath::Sin(Theta));
}
void ZrFrontFascia()
{
    constexpr int N=67;
    const auto Across=[&](int K){return K/33.-1.;};
    // Split the sheet exactly at the open side tangencies. Across the top
    // there is ONLY AIR under the unbroken brow, including above each fin.
    for(double Edge:{0.,1.})
        for(int Band=0;Band<3;++Band) {
            if(Edge>.5 && Band!=1) continue; // outboard ends share the physically creased cheek press
            const double W=ZrPortU(Edge); const double Bounds[]={-1.,-W,W,1.};
            const int Cols=Band==1?N:9;
            Surface(M,EPressFace::End,9,Cols,[&](int J,int K){
                const double U=FMath::Lerp(Bounds[Band],Bounds[Band+1],K/double(Cols-1));
                return FVector(Nose,U,Edge>.5?FMath::Lerp(ZrBrowV(U),1.,J/8.):
                                               FMath::Lerp(0.,ZrFloorV(U),J/8.));
            },Paint);
        }
    for(double S:{-1.,1.}) ZrCheekPress(S);
    // Recessed radiator packet. Squeezing only the throat (not the front
    // opening) gives real, lit duct returns behind the leading paint edge.
    const auto Duct=[&](double A,double T,double D) {
        const double H=FMath::Lerp(T,.5+(T-.5)*.84,D);
        return ZrMouth(A*(1.-.046*D),H)-X*(D*(12.+4.*(1.-Sq(A))));
    };
    for(double E:{0.,1.}) {
        M.Patch(6,N,[&](int J,int K){return Duct(Across(K),E,(E>.5?5-J:J)/5.);},Carbon);
    }
    for(double S:{-1.,1.}) {
        M.Patch(6,25,[&](int J,int K){return Duct(S,K/24.,(S>0?J:5-J)/5.);},Carbon);
    }
    M.Patch(11,N,[&](int J,int K){return Duct(Across(K),J/10.,1.);},Inlet);
    const FColor CoreRim(53,58,63,216), DuctTrim(26,29,33,213);
    // On the physical ZTK the upper volume includes a carbon brow/impact
    // lip: slightly deep at centre, vanishing into the outer radiator ends.
    M.Patch(5,N,[&](int J,int K){
        const double A=Across(K), V=1.-Ease(J/4.);
        const double H=1.-.135*(.57+.43*Ease((.76-FMath::Abs(A))/.30))*V;
        return ZrMouth(A,H)-X*(.30+.75*V)+Z*(-.10*(1.-V));
    },DuctTrim);
    // The radiator impact block under the centre brow is opaque and
    // continues down behind the grille carrier. A thin top ribbon with air
    // beneath it left open sky between the nose and the transverse vane in
    // profile. The real block progressively retreats going down and out,
    // opening the side radiator rather than sealing it with a flat card.
    for(int32 I=0;I<3;++I) {
        M.Patch(4,71,[&](int J,int K){
            const double A=.684*(K/35.-1.),T=1.-(I+J/3.)/3.;
            return ZrImpactBlock(A,T);
        },I==2?Carbon:DuctTrim);
    }
    // The core fins and open hex webs are separate from the vane. Side
    // cooling packets are densely slatted; the centre has coarse hex cells.
    for(double S:{-1.,1.}) {
        for(int L=1;L<11;++L)
            M.Patch(2,18,[&](int J,int K){
                const double A=S*(.60+.36*K/17.), T=.025+.084*L+.015*(S>0?J:1-J);
                return Duct(A,T,.80)-X*(J*.22);
            },CoreRim);
    }
    for(int R=0;R<6;++R) for(int C=-6;C<=6;++C) {
        const double A=.088*(C+.5*(R&1)), H=.13+.126*R;
        if(FMath::Abs(A)>.56) continue;
        for(int I=0;I<3;++I) {
            const auto End=[&](int J) {
                const double T=UE_DOUBLE_PI*(I+J)/6.;
                return Duct(A+.0505*FMath::Sin(T),H+.084*FMath::Cos(T),.74);
            };
            M.Line(End(0),End(1),X,.37,CoreRim);
        }
    }
    // Across-car aero vane, deep and tapered. It ties into the outboard
    // radiator cheeks but does not turn into a body-colour pillar above it.
    M.Skin(49,10,[&](int K,double Theta){return ZrCrossVane(K/24.-1.,Theta);},Carbon);
    // Two formed, asymmetrical triangular buttresses. The exposed ridge
    // runs OUT as it rises and back into the vane; the foot grows broad
    // in depth and cross-section. Section joins are closed without decals.
    for(double S:{-1.,1.}) {
        const auto P=[&](int J,int K){
            const double T=J/10., A=.481+.123*T;
            // Start inside the painted sill; terminate inside the actual
            // vane ellipse, not at a neighbouring approximate height.
            const double H=T*(.44+.23*Sq(A));
            const auto Root=ZrMouth(S*A,H)-X*(3.15*T)-Z*(.18+.30*T);
            const double W=FMath::Lerp(13.2,1.22,T),D=FMath::Lerp(13.7,2.9,T);
            switch(K) {
                case 0: return Root;
                case 1: return Root-X*(.90*D)+Y*(S*W);
                case 2: return Root-X*(1.14*D)+Y*(S*W*.74);
                default:return Root-X*(.51*D)-Y*(S*.78);
            }
        };
        for(int Face=0;Face<4;++Face)
            M.Patch(11,2,[&](int J,int K){return P(J,(Face+(S>0?K:1-K))%4);},
                Face==0 || Face==3?Paint:Carbon);
        const FVector Tip=(P(10,0)+P(10,1)+P(10,2)+P(10,3))*.25;
        const int Base=M.P.Num(); M.Vertex(Tip,Z,Carbon);
        for(int K=0;K<4;++K) M.Vertex(P(10,K),Z,Carbon);
        for(int K=0;K<4;++K) M.Tri(Base,Base+1+K,Base+1+(K+1)%4);
    }
}
void ZrFrontSplitter()
{
    // The visible edge is in front of the painted chin, never 11 cm behind
    // it. It overlaps the underside, then turns under as a thin carbon foil.
    const auto Blade=[&](int K,double V,double H) {
        const double A=K/36.-1., W=FMath::Abs(A);
        const auto Lip=Skin(Nose,A,.083);
        const double Delta=FMath::Lerp(-15.,1.50+2.6*Bell((W-.44)/.13),V);
        return FVector(Lip.X+Delta, A*(91.8+7.0*Ease((W-.80)/.20)*V),
                       15.0+.80*Sq(A)-1.72*Ease((W-.24)/.16)+.50*V+1.04*H);
    };
    M.Patch(5,73,[&](int J,int K){return Blade(K,1.-J/4.,1.);},Carbon);
    M.Patch(5,73,[&](int J,int K){return Blade(K,J/4.,0.);},Carbon);
    M.Patch(2,73,[&](int J,int K){return Blade(K,1.,J);},Carbon);
    for(int K:{0,72}) M.Patch(2,5,[&](int J,int L){return Blade(K,(K?4-L:L)/4.,J);},Carbon);
}
