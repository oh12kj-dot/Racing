#pragma once
// Static, badge-free inlays in the cabin mesh. One mesh section, no fonts,
// render targets, textures or per-frame text work. The live instruments in
// the driver's binnacle remain driven by the replay, not the display pages.
namespace ConsoleArt
{
    inline const FColor Porcelain(182,199,204,19),Fog(106,135,152,19),Ocean(75,159,190,19),
        Ember(202,95,47,19),Coral(184,54,47,19),Leaf(86,147,135,19),Blue(77,109,189,19),
        Brushed(126,135,145,121),Graphite(40,44,48,128);

    // Layout in centimetres: +u right, +v up. The optional curvature follows
    // the G87's continuous glass, including the far edge of the navigation.
    struct FPanel
    {
        FMesh& M;
        FVector Centre;
        double Scale=1.,Curve=0.;

        FVector At(double U,double V,double D=0.) const
        {
            const double B=Centre.Y+U*Scale;
            return {Centre.X-Curve*Sq((B+18.)/35.)-D,B,Centre.Z+V*Scale};
        }
        void Line(double U,double V,double A,double B,double Width,FColor Tint,double D=.018) const
        {
            M.Line(At(U,V,D),At(A,B,D),-X,Width*Scale,Tint);
        }
        void Circle(double U,double V,double Radius,double Width,FColor Tint,
                    double Start=0.,double Span=2.*PI,int Steps=24) const
        {
            M.Patch(2,Steps+1,[&](int J,int K){
                const double A=Start+Span*(K/double(Steps));
                const double R=Radius+.5*Width*(1.-2.*J);
                return At(U+R*FMath::Sin(A),V+R*FMath::Cos(A),.032);
            },Tint);
        }
        // Three-by-five laser legends. Merge adjacent lit pixels per row.
        void Mark(const char* Word,double U,double V,double H,FColor Tint) const
        {
            static constexpr int Marks[]={
                // 0-9, followed by A-Z
                0x7b6f,0x2c97,0x73e7,0x73cf,0x5bc9,0x79cf,0x79ef,0x7249,0x7bef,0x7bcf,
                0x2bed,0x6bae,0x7927,0x6b6e,0x79a7,0x79a4,0x396b,0x5bed,0x7497,0x126a,
                0x5bad,0x4927,0x5fed,0x5ffd,0x2b6a,0x7be4,0x2b7b,0x7bad,0x388e,0x7492,
                0x5b6f,0x5b6a,0x5bfd,0x5aad,0x5a92,0x72a7
            };
            int Length=0;
            while(Word[Length]) ++Length;
            const double Dot=.2*H;
            for(int J=0;J<Length;++J)
            {
                const char C=Word[J];
                const int Id=C>='0'&&C<='9'?C-'0':C>='A'&&C<='Z'?C-'A'+10:-1;
                if(Id<0) continue;
                const double Left=U+(4.*J-2.*Length+.5)*Dot;
                for(int K=0;K<5;++K)
                {
                    const int Bits=(Marks[Id]>>(12-3*K))&7;
                    const double Height=V+(2.-K)*Dot;
                    int I=0;
                    while(I<3)
                    {
                        if(!(Bits&(4>>I))) {++I;continue;}
                        const int First=I;
                        do {++I;} while(I<3&&(Bits&(4>>I)));
                        Line(Left+First*Dot,Height,Left+I*Dot,Height,Dot*1.014,Tint,.061);
                    }
                }
            }
        }
    };

    // A fixed overview of the in-game venue, not a fake GPS reading. This
    // closed polyline is simplified from the project's own Aoyama centreline.
    inline void Circuit(const FPanel& P,FColor Trail,bool Day)
    {
        static constexpr double Ring[][2]={
            {0.503,-0.450},{0.485,-0.513},{0.445,-0.564},{0.388,-0.595},{0.323,-0.601},
            {-0.657,-0.331},{-0.735,-0.266},{-0.987,0.148},{-0.993,0.224},{-0.724,0.556},
            {-0.674,0.558},{-0.554,0.502},{-0.079,0.602},{0.486,0.527},{0.989,0.298},
            {1.000,0.275},{0.984,0.255},{0.723,0.230},{0.685,0.205},{0.520,-0.254},
            {0.503,-0.450}
        };
        const FColor Road=Day?FColor(56,91,117,19):Fog;
        for(int I=0;I<int(UE_ARRAY_COUNT(Ring))-1;++I)
        {
            const auto& A=Ring[I];
            const auto& B=Ring[I+1];
            P.Line(A[0],A[1],B[0],B[1],.067,Road,.102);
            P.Line(A[0],A[1],B[0],B[1],.034,Trail,.133);
        }
        P.Circle(.503,-.45,.048,.039,Ember);
    }

    // Separate applications, rather than the same bar graph eight times.
    inline void Launcher(const FPanel& P,int ID,FColor Ink)
    {
        static constexpr const char* Name[]={"NAV","AUDIO","PHONE","LINK","TRIP","CLOCK","SET","INFO"};
        P.Mark(Name[ID],0.,-.936,.446,Ink);
        switch(ID)
        {
        case 0:
            P.Line(-.55,-.22,0.,1.06,.191,Ink);
            P.Line(0.,1.06,.52,-.22,.191,Ink);
            P.Line(-.56,-.22,.49,-.22,.154,Ink);
            break;
        case 1:
            P.Line(-.43,.97,.5,1.084,.23,Ink);
            for(double S:{-.42,.51})
            {
                P.Line(S,1.02,S,-.12,.156,Ink);
                P.Circle(S-.121,-.115,.139,.176,Ink,0.,2.*PI,10);
            }
            break;
        case 2:
            P.Line(-.56,1.06,-.56,-.04,.137,Ink);
            P.Line(-.56,-.04,.47,-.04,.137,Ink);
            P.Line(.47,-.04,.47,1.06,.137,Ink);
            P.Line(.47,1.06,-.56,1.06,.137,Ink);
            P.Line(-.18,.18,.11,.18,.14,Ink);
            break;
        case 3:
            for(int J=0;J<3;++J) P.Circle(0.,-.23,.29+J*.39,.141,Ink,-.795,1.59,9);
            break;
        case 4:
            for(int J=0;J<4;++J) P.Line(-.56+.38*J,-.19,-.56+.38*J,.24+.286*J,.223,Ink);
            break;
        case 5:
            P.Circle(0.,.39,.647,.144,Ink);
            P.Line(0.,.32,0.,.819,.129,Ink);
            P.Line(0.,.39,.354,.19,.13,Ink);
            break;
        case 6:
            for(int J=0;J<3;++J)
            {
                const double V=J*.49-.12,U=J==1?-.34:.21;
                P.Line(-.72,V,.69,V,.141,Ink);
                P.Line(U,V-.205,U,V+.205,.204,Ink);
            }
            break;
        default:
            P.Circle(0.,.39,.679,.13,Ink);
            P.Mark("I",0.,.37,.71,Ink);
        }
    }

    inline void Rotary(FMesh& M,FVector P,double R,int Mode,bool Warm=false)
    {
        // Axial turned lip, exposed dark shoulder and inset legend. Keep the
        // metal profile attached to the underlying physical control.
        const FPanel Dial{M,P,R};
        M.Patch(4,32,[&](int J,int K){
            const double A=PI*K/16.;
            constexpr double Radius[]={1.014,1.02,.957,.911},D[]={-.29,.03,.117,.11};
            return Dial.At(Radius[J]*FMath::Sin(A),Radius[J]*FMath::Cos(A),D[J]);
        },Brushed,true);
        const FColor Ink=Warm?Ember:Porcelain;
        if(Mode==0)
        {
            for(int I=0;I<4;++I)
            {
                const double V=I*PI*.5;
                Dial.Circle(0.,0.,.384,.15,Ink,V,.9,6);
            }
            Dial.Mark("AUTO",0.,-.625,.267,Ink);
        }
        else
        {
            Dial.Circle(0.,0.,.804,.072,Blue,-2.10,1.83,12);
            Dial.Circle(0.,0.,.804,.072,Coral,.27,1.83,12);
            Dial.Line(0.,.899,0.,.622,.104,Ink);
            Dial.Mark(Mode<0?"21":"22",0.,-.005,.542,Ink);
            Dial.Circle(.496,.213,.076,.066,Ink,0.,2.*PI,12);
        }
    }

    inline void SelectorBoot(FMesh& M,FVector Base,FVector End,double HalfWidth,FColor Thread)
    {
        // Relaxed leather gaiter follows the selector, not a rigid cylinder.
        const auto At=[&](double T,double A){
            const double R=FMath::Lerp(HalfWidth,1.62,T)+.164*FMath::Sin(7.*A+T*1.34)*FMath::Sin(PI*T);
            return FMath::Lerp(Base,End,T)+R*FVector(1.03*FMesh::Round(FMath::Cos(A),.73),
                FMesh::Round(FMath::Sin(A),.73),.058*FMath::Sin(A*3.+T*2.02));
        };
        M.Skin(9,28,[&](int J,double A){return At(J/8.,A);},Hide,false);
        for(double S:{-1.,1.}) for(int J=0;J<7;++J)
        {
            const double A=PI+S*.66;
            const FVector Out(-.77,S*-.638,0.);
            M.Line(At(J/7.,A)+Out*.039,At((J+.76)/7.,A)+Out*.039,Out,.097,Thread);
        }
    }
}
