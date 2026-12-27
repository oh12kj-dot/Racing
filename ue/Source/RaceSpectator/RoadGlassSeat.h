#pragma once
// Included inside RoadArt. Fit the deck TO the glass, rather than copying
// every fender peak, shut line and power bulge into a laminated windscreen.
// Values are in cm. Positive sweep means the centre projects away from the
// cabin; positive drop means the corners sit lower than the centre.
namespace BodyBuck
{
    struct FSeat
    {
        double Sweep, Lift, Drop, Blend;
        FVector Dress(FVector P,double Along,double U,double Opening,double V,double DeckZ,double FormedZ,bool Front) const
        {
            if(V<=.84 || FMath::Abs(Along)>=Blend || FMath::Abs(U)>=1.) return P;
            // The seam is a single, symmetric crown. Fade its influence out
            // into the surrounding sheet with zero slope at both ends,
            // preserving every arch, door edge, bumper and overall length.
            const double Weight=Ease(1.-FMath::Abs(Along)/Blend)*Ease((V-.84)/.16)
                *Ease((1.-FMath::Abs(U))/(1.-Opening));
            const double R2=Sq(U/Opening);
            P.X+=(Front?1.:-1.)*Weight*Sweep*(1.-R2);
            P.Z+=Weight*(DeckZ+Lift-Drop*R2-FormedZ);
            return P;
        }
    };
    struct FGlassFit
    {
        FSeat Front,Rear;
        double Brow,Crown,WindBow,HatchBow;
        // Blend the two headers through the roof; the centre is always
        // forward of the A-pillar tips and aft of the C-pillar tips.
        double Header(double T,double U) const
        {
            return FMath::Lerp(-Crown,Brow,T)*(.19-Sq(U));
        }
        // Identical boundary curve for glass, side windows and pillars.
        double Rise(double V,double T) const
        {
            return FMath::Lerp(HatchBow,WindBow,T)*4.*V*(1.-V)*(.67+.66*V);
        }
    };
    inline constexpr FGlassFit GlassFit[]={
        {{6.8,.89,1.09,39.},{5.2,1.49,-.48,31.},4.62,4.38,3.13,2.16}, // A90
        {{5.7,1.09,1.57,38.},{4.8,.26,1.64,25.},5.23,4.79,2.18,1.52}, // RZ34
        {{5.8,1.41,1.18,34.},{4.1,.87,.37,28.},4.79,4.12,3.23,1.89}, // S650
        {{6.3,.78,.93,32.},{4.4,.61,.86,26.},4.21,4.18,2.39,2.12}, // G87
        {{7.4,1.89,.48,33.},{5.4,.67,.57,27.},5.60,5.06,3.47,2.41}, // 982
        {{7.9,.28,.56,31.},{4.4,1.35,1.41,25.},5.78,4.05,0.,0.}, // 4S, paired rails
        {{6.1,.16,1.69,32.},{5.9,.79,2.05,30.},4.94,4.82,0.,0.}, // R35, paired rails
        {{6.6,.44,2.36,27.},{3.9,-.22,6.44,23.},5.72,3.97,2.57,2.16}, // FL5
        {{5.9,.51,1.79,31.},{4.7,.27,2.81,26.},5.36,4.71,2.36,2.29}  // ZN8
    };

    // A two-sided transparent grid can overlap itself at grazing angles.
    // Submit the outer strips last, rather than restarting the painter's
    // order on every transverse row (visible teeth in a side-on view).
    inline void PaneIndices(FMesh& Out,int Base,int Rows,int Cols)
    {
        for(int I=0;I<Cols-1;++I)
        {
            const int K=Cols/2+(I%2?1+I/2:-I/2);
            for(int J=1;J<Rows;++J) {
                const int A=Base+J*Cols+K;
                Out.Tri(A-Cols-1,A-Cols,A-1);
                Out.Tri(A-1,A-Cols,A);
            }
        }
    }
    template<class Surface>
    static void LaminatedPane(FMesh& Out,int Rows,int Cols,Surface Wind)
    {
        const int Base=Out.P.Num();
        for(int J=0;J<Rows;++J) for(int K=0;K<Cols;++K)
        {
            const double V=double(J)/(Rows-1),U=2.*K/(Cols-1)-1.;
            const FVector X0=Wind(V,FMath::Min(1.,U+.001))-Wind(V,FMath::Max(-1.,U-.001));
            const FVector Y0=Wind(FMath::Min(1.,V+.001),U)-Wind(FMath::Max(0.,V-.001),U);
            Out.Vertex(Wind(V,U),FVector::CrossProduct(X0,Y0).GetSafeNormal(),Ice);
        }
        PaneIndices(Out,Base,Rows,Cols);
    }

    // Place rubber and the two articulated arms against the actual
    // laminated surface. V rises from the cowl, U runs across the car.
    // Set while the grid is built for a wet race: FRaceWetVisuals draws the working wipers instead.
    inline bool bWorkingWipers=false;
    template<class Pane>
    static void ParkedWipers(FMesh& M,Pane Wind,bool RightHand)
    {
        if(bWorkingWipers) return;
        const auto At=[&](double V,double U,double Height) {
            const FVector Across=Wind(V,U+.001)-Wind(V,U-.001);
            const FVector Up=Wind(V+.001,U)-Wind(V-.001,U);
            return Wind(V,U)+Height*FVector::CrossProduct(Across,Up).GetSafeNormal();
        };
        const double Side=RightHand?1.:-1.;
        for(double C:{-.414,.409})
        {
            const double V=C>0.?.079:.094;
            const double Length=C>0.?.381:.357;
            const auto Blade=[&](double T,double H) {
                return At(V+.014*T+.011*Sq(T),Side*(C+Length*T),H);
            };
            const double Pivot=Side*(C+.209);
            M.Rod(At(.011,Pivot,-.17),At(.011,Pivot,1.04),.89,Black,8);
            M.Rod(At(.011,Pivot,.92),At(.036,Side*(C+.088),.94),.57,Black,7,.76);
            M.Rod(At(.036,Side*(C+.088),.94),Blade(0.,.73),.51,Black,7,.76);
            for(int J=0;J<12;++J)
                M.Rod(Blade(J/6.-1.,.32),Blade((J+1)/6.-1.,.32),.332,Black,6);
        }
    }

    inline FVector JoinGlass(FVector P,int Id,const FShape& D,double Q,double U,double V,double Opening,double Mean,double Formed)
    {
        const bool Front=Q>0.;
        const FSeat& Seat=Front?GlassFit[Id].Front:GlassFit[Id].Rear;
        return Seat.Dress(P,Front?Q-D.Cowl:Q+D.Hatch,U,Opening,V,Mean,Formed,Front);
    }
}
