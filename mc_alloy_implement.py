from pathlib import Path
import numpy as np
p=Path('mc-alloy/ue/Source/RaceSpectator');z=np.load('mc_3windows.npz');a=z['poly'];r=np.linalg.norm(a,axis=1);a*=np.minimum(1.,.965/np.maximum(r,1e-6))[:,None]
d='    inline static constexpr FWindowMark McWindow[] = {\n'+'\n'.join('        '+', '.join('{%+.5f,%+.5f}'%tuple(v) for v in a[j:j+4])+',' for j in range(0,len(a),4))+'\n    };\n'
(p/'RoadMc20WindowAlloy.inl').write_text('''// FEuroRoadAxle member: MC20 white OEM coupe wheel. Factored as an open
// casting; no artwork, disc-shaped overlay or new wheel/tyre transform.
    struct FWindowMark { double X,Z; };
'''+d+'''    static FVector2D WindowPath(double T)
    {
        constexpr int N=sizeof(McWindow)/sizeof(*McWindow);
        while(T<0.) T+=N;
        const int J=int(T)%N; const double S=T-FMath::FloorToDouble(T);
        const auto V=[](int I){return FVector2D(McWindow[(I+N)%N].X,McWindow[(I+N)%N].Z);};
        // Low-tension interpolant: round a machined apex without erasing flats.
        const auto P=V(J),Q=V(J+1),M=(V(J+1)-V(J-1))*.27,B=(V(J+2)-V(J))*.27;
        return P*(1.+S*S*(2.*S-3.))+M*(S*(1.-S)*(1.-S))+Q*(S*S*(3.-2.*S))+B*(S*S*(S-1.));
    }
    void McBirdcageAlloy(FMesh& M,double L) const
    {
        constexpr int N=sizeof(McWindow)/sizeof(*McWindow);
        constexpr int Steps=N*3;
        const FColor DarkCast(51,55,59,131), CutFace(177,182,187,111);
        for(int J=0;J<3;++J)
        {
            const double A=2.*PI*J/3.;
            const FVector U=Rad(A+PI*.5),V=Rad(A);
            const auto At=[&](FVector2D P,double Depth){return (U*P.X+V*P.Y)*L+Y*(Side*(W-Depth));};
            const auto Belt=[&](double t,double dx,double depth) {
                const auto P=WindowPath(t);
                const auto D=(WindowPath(t+.002)-WindowPath(t-.002)).GetSafeNormal();
                // Right normal points toward the interior for this clockwise marking.
                const FVector2D Out(-D.Y,D.X);
                return At(P+Out*(dx/L),depth+.93*(1.-FMath::Clamp(P.Size(),0.,1.)));
            };
            // Five profiles across a hollow rail, not a cap closing the window.
            const double offsets[]={-1.03,-.70,-.43,.20,.60,1.14};
            const double depths []={ 3.66,1.78,1.06,.99,1.38,3.55};
            for(int S=0;S<5;++S)
            {
                const auto Swatch=S==2?CutFace:DarkCast;
                M.Patch(2,Steps,[&](int Q,int K){
                    const int P=Side<0.?S+Q:S+1-Q;
                    return Belt(K/3.,offsets[P],depths[P]);
                },Swatch,true);
            }
            // A tubular web halfway between neighboring windows connects hub
            // and barrel. It does not fill any of the three apertures.
            const double B=A+PI/3.;const auto R0=Rad(B),Cross=Rad(B+PI*.5);
            M.Skin(13,12,[&](int K,double P){
                const double T=K/12., H=FMath::Lerp(4.22,L-.62,T);
                const double Width=2.46-.81*FMath::Sin(PI*T)+.44*T;
                return R0*H+Cross*(Width*FMesh::Round(FMath::Sin(P),.75))+
                    Y*(Side*(W-2.95-.45*Sq(2.*T-1.)+1.23*FMesh::Round(FMath::Cos(P),.72)));
            },DarkCast);
            // Each chevron's inner point reaches the physical center casting.
            const auto Inward=WindowPath(13.);
            for(double S:{-1.,1.}){
                M.Skin(7,9,[&](int K,double P){
                    const double T=K/6.;
                    const auto Centre=FMath::Lerp(FVector2D(.057*S,.172),Inward+FVector2D(.030*S,.012),T);
                    return At(Centre+FVector2D(.042*FMath::Sin(P),0.),2.87+1.12*FMath::Cos(P));
                },DarkCast);
            }
        }
    }
''',encoding='utf8')
f=p/'RoadDb11Mc20Wheels.h';s=f.read_text(encoding='utf8');s=s.replace('    FMesh RollingMesh() const','#include "RoadMc20WindowAlloy.inl"\n    FMesh RollingMesh() const',1)
s=s.replace('}},EuroRoad::Satin);','}},Mc?FColor(70,74,78,157):EuroRoad::Satin);',1)
s=s.replace('        const int N=Mc?5:10;','        if(Mc) McBirdcageAlloy(M,L);\n        const int N=Mc?0:10;',1)
s=s.replace('M.Rod(Y*(Side*(W-3.2)),Y*(Side*(W-2.13)),3.61,Steel,32);','M.Rod(Y*(Side*(W-3.2)),Y*(Side*(W-2.13)),Mc?2.79:3.61,Mc?FColor(57,61,65,148):Steel,32);')
f.write_text(s,encoding='utf8')
