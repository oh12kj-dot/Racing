#pragma once
namespace EuroRoad
{
    // Surface aperture parameterization. Never place opaque backing across
    // the surrounding paint; every face reuses the skin's 3-D seat.
    template<class At> inline FVector Sample(FOpening A,At Point,double U,double V,double Z)
    {
        const double S=FMath::Lerp(A.Rows[0].X,A.Rows[A.Count-1].X,U);
        const auto B=Bounds(A,S);
        return Point(S,FMath::Lerp(B.Low,B.High,V),Z);
    }
    template<class At> inline void Lip(FMesh& M,FOpening A,At Pt,double Depth,FColor Ink,bool Flip,
        bool CloseStart=true,bool CloseEnd=true)
    {
        const auto P=[&](double U,double T,double D) {return Sample(A,Pt,U,T,D);};
        for(double V:{0.,1.})
            Strip(M,0.,1.,30,6,Flip==(V==0.),[&](double U,double T) {
                return P(U,V,T*Depth);
            },Ink);
        for(double U:{0.,1.})
            if(U==0.?CloseStart:CloseEnd)
                Strip(M,0.,1.,9,6,Flip==(U==1.),[&](double V,double T) {
                    return P(U,V,T*Depth);
                },Ink);
    }
    template<class At> inline void Well(FMesh& M,FOpening A,At Pt,double D,FColor Ink,bool Flip)
    {
        Strip(M,0.,1.,30,9,Flip,[&](double U,double V){return Sample(A,Pt,U,V,D);},Ink);
    }
    inline void Tube(FMesh& M,FVector Centre,double Ry,double Rz,double D,FColor Edge)
    {
        for(bool Inside:{false,true})
            M.Patch(6,36,[&](int J,int K){
                const double T=2.*PI*(Inside?35-K:K)/36.;
                const double F=Inside?.78+.12*(5-J)/5.:.90+.10*FMath::Sin(PI*J/10.);
                return Centre+FVector(D*J/5.,Ry*FMath::Cos(T)*F,Rz*FMath::Sin(T)*F);
            },Inside?LensDark:Edge,true);
        M.Oval(Centre+FVector(D+.20,0.,0.),{.18,.78*Ry,.78*Rz},Under,24);
    }
    inline void Face(FMesh& M,FMesh& Stop,FOpticalHardware& O,const FSkin& S,FColor Paint,FVector& Plate)
    {
        bool Mc=S.Mc;
        for(bool Front:{false,true}) for(double Side:{-1.,1.})
        {
            const double Q=Front?S.Front:S.Rear;
            const bool Flip=(Side>0.)==Front;
            const auto Pt=[&](double U,double V,double D){return S.Point(Q,Side*U,V)-X*(Front?D:-D);};
            const auto Low=Front?(Mc?Opening(McCooler):Opening(DbCooler)):(Mc?Opening(McLower):Opening(DbLower));
            const auto High=Front?(Mc?Opening(McMouth):Opening(DbMouth)):(Mc?Opening(McTail):Opening(DbTail));
            WithCuts(M,0.,1.,Low,High,Flip,[&](double U,double V){return Pt(U,V,0.);},Paint,52);
            // The Aston's chin is continuous across the centre. Do not
            // emit a transverse return where its two symmetric lips meet.
            Lip(M,Low,Pt,5.4,Matrix,Flip,Front&&Mc);
            Well(M,Low,Pt,Front?10.5:11.7,Under,Flip);
            Lip(M,High,Pt,Front?12.2:2.7,Front?Matrix:LensDark,Flip,!Front);
            if(Front)
            {
                Well(M,High,Pt,17.,Under,Flip);
                if(Mc)
                {
                    for(int J=0;J<6;++J)
                    for(int I=0;I<13;++I)
                    {
                        const double U=(I+.37+.34*(J&1))/13.0,V=(J+.5)/6.;
                        if(U>.91 && (J==0||J==5)) continue;
                        const auto C=Sample(High,Pt,U,V,6.45);
                        const auto K=Sample(High,Pt,FMath::Min(U+.037,1.),V,6.45);
                        const auto L=Sample(High,Pt,U,V+.052,6.45);
                        for(int Edge=0;Edge<6;++Edge)
                        {
                            const auto P=[&](int E){const double A=2.*PI*E/6.;
                                return C+(K-C)*FMath::Cos(A)+(L-C)*FMath::Sin(A);};
                            M.Line(P(Edge),P(Edge+1),X,.36,Matrix);
                        }
                    }
                    // The three prongs rise from a neck ahead of the mesh.
                    const FVector P=Pt(0.,.41,4.0);
                    M.Line(P-Z*4.5,P+Z*4.9,X,.84,Satin);
                    for(double Arm:{-1.,1.})
                    {
                        M.Line(P-Z*1.53,P+Y*Arm*2.43+Z*1.49,X,.68,Satin);
                        M.Line(P+Y*Arm*2.43+Z*1.49,P+Y*Arm*3.15+Z*4.03,X,.66,Satin);
                    }
                }
                else
                {
                    // Dark AMR horizontal blades follow the horseshoe, not
                    // a texture pasted across the centre opening.
                    for(int I=0;I<8;++I)
                    for(int K=0;K<25;++K)
                    {
                        const double V=.105+.111*I;
                        M.Line(Sample(High,Pt,K/25.,V,3.7),Sample(High,Pt,(K+1)/25.,V,3.7),
                            X,I==0?.72:.54,I==0?Satin:Matrix);
                    }
                    for(int I=1;I<=5;++I)
                    {
                        const double U=.15*I;
                        M.Line(Sample(High,Pt,U,0.,8.6),Sample(High,Pt,U,1.,8.6),X,.51,Under);
                    }
                }
                for(int I=1;I<4;++I)
                for(int K=0;K<13;++K)
                    M.Line(Sample(Low,Pt,K/13.,I*.23,4.2),Sample(Low,Pt,(K+1)/13.,I*.23,4.2),
                        X,.4,Matrix);
            }
            else
            {
                Well(M,High,Pt,3.6,OffRed,Flip);
                Strip(O.Garnet,0.,1.,34,8,Flip,[&](double U,double V) {
                    return Sample(High,Pt,U,V,.37-.13*Bell((V-.5)/.3));
                },Mc?FColor(62,20,26,141):Garnet);  // MC20 lenses are smoked
                for(int I=0;I<31;++I)
                {
                    const double U0=I/31., U1=(I+1)/31.;
                    const double K0=Mc?.783:.802-.192*Ease((U0-.74)/.26);
                    const double K1=Mc?.783:.802-.192*Ease((U1-.74)/.26);
                    M.Line(Sample(High,Pt,U0,K0,1.2),Sample(High,Pt,U1,K1,1.2),-X,
                        Mc?.58:.40,OffRed);
                    // The MC20 has two separate guides; the inner lower
                    // crescent terminates before the lens wraps outward.
                    if(Mc&&I>=3&&I<=24)
                        M.Line(Sample(High,Pt,U0,.27,1.11),Sample(High,Pt,U1,.27,1.11),-X,.69,OffRed);
                    Stop.Line(Sample(High,Pt,U0,K0,.25),Sample(High,Pt,U1,K1,.25),-X,.52,LitRed);
                }
                const double Pos=Mc?.365:.687;
                const double V=Mc?.31:.228;  // MC20 pipes ~40 cm (rear photos)
                const auto Pipe=Pt(Pos,V,1.5);
                Tube(M,Pipe,Mc?4.62:5.18,Mc?4.44:4.13,6.5,Satin);
                for(int I=0;I<3;++I)
                {
                    const double U=.11+.13*I;
                    const auto A=Pt(U,.10,0.8), B=Pt(U,.24,19.);
                    M.Patch(8,4,[&](int J,int K){
                        return FMath::Lerp(A,B,J/7.)+Y*(K/3.-.5)*.75-Z*1.65*FMath::Sin(PI*J/14.);
                    },Carbon);
                }
                if(Side>0.) Plate=Pt(0.,Mc?.680:.435,0.)-X*.14;
            }
        }
    }
    inline void Headlamps(FMesh& M,FOpticalHardware& Optics,const FSkin& S)
    {
        const auto Hole=S.Mc?Opening(McHead):Opening(DbHead);
        const auto Duct=S.Mc?Opening(McBonnetGills):Opening(DbBonnetGills);
        for(double Side:{-1.,1.})
        {
            const auto Point=[&](double Q,double U,double D){
                return S.Point(Q,U*Side,1.)-FVector(.57,0.,.82)*D;
            };
            Lip(M,Hole,Point,4.35,LensDark,Side>0.);
            Well(M,Hole,Point,5.45,Under,Side>0.);
            // Dull graphite carrier behind the glass is the visible shape;
            // neither of these housings is an exposed chrome bowl. Keep the
            // cover separate while seating the emitters below its return.
            Strip(M,0.,1.,34,12,Side>0.,[&](double U,double V){
                return Sample(Hole,Point,U,V,2.68+.64*Sq(2.*V-1.));
            },FColor(24,29,34,188));
            Strip(Optics.Polycarbonate,0.,1.,33,8,Side>0.,[&](double U,double V){
                return Sample(Hole,Point,U,V,.72-.10*Bell((V-.5)/.32));
            },FColor(92,120,142,78));
            Lip(M,Duct,Point,4.,Matrix,Side>0.);
            Well(M,Duct,Point,6.9,Under,Side>0.);
            for(int K=0;K<(S.Mc?3:2);++K)
            {
                const double U=(S.Mc?.26:.29)+(S.Mc?.215:.25)*K;
                const auto C=Sample(Hole,Point,U,.56,2.63);
                M.Oval(C,{.69,S.Mc?1.18:1.49,.61},LensDark,16);
                M.Oval(C+FVector(.46,0.,.25),{.32,S.Mc?.84:1.10,.42},
                    FColor(73,91,111,98),18);
                Optics.Reflectors.Oval(C+FVector(.67,0.,.28),{.12,S.Mc?.28:.41,.19},
                    Satin,14);
            }
            for(int K=0;K<21;++K)
            {
                const double A=.069+.862*K/21., B=.069+.862*(K+1)/21.;
                // The fixed clear light guide is barely visible unlit.
                // Avoid a broad glowing outline when driving in daylight.
                const double SideU=S.Mc?.21:.23;
                M.Line(Sample(Hole,Point,A,SideU,1.65),Sample(Hole,Point,B,SideU,1.65),Z,
                    S.Mc?.35:.30,FColor(155,177,189,77));
            }
            for(int K=0;K<5;++K)
            {
                const double U=.18+.144*K;
                M.Line(Sample(Duct,Point,U,.03,2.08),Sample(Duct,Point,U,.97,2.08),Z,.47,Matrix);
            }
        }
    }
}
