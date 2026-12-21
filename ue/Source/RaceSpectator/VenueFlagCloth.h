#pragma once

#include "CoreMinimal.h"

// Cloth of the venue flags (venue-liveliness stage 2): rest mesh per material section and a pose that is a
// pure function of the picture time, so pause stops the flags and seek shows the same pose.
// Built by VenueBackgroundFill.inl, drawn by a UVenueCrowdMesh owned by FVenueFacilities.
// Flags on poles that wave with the picture time (pause stops them, seek shows the same pose).
// The cloth is a 6 x 3 grid per flag, posed on the game thread only while the flags are on screen.
struct FVenueFlagCloth
{
    struct FFlag { FVector Hoist; FVector Fly; FVector Side; double Width, Height; float Phase; int32 Section; int32 First; };
    TArray<FFlag> Flags;
    TArray<int32> Sections;                 // finish index per section
    TArray<TArray<int32>> Indices;          // per section
    TArray<TArray<FVector>> RestPositions;  // per section
    TArray<TArray<FVector>> RestNormals;
    static constexpr int32 Cols=6, Rows=3;

    int32 SectionFor(int32 Finish)
    {
        int32 I=Sections.Find(Finish);
        if (I==INDEX_NONE)
        {
            I=Sections.Add(Finish);
            Indices.AddDefaulted(); RestPositions.AddDefaulted(); RestNormals.AddDefaulted();
        }
        return I;
    }

    // Writes the pose of every flag at time T into the per-section arrays.
    void Pose(double T,TArray<TArray<FVector>>& Positions,TArray<TArray<FVector>>& Normals) const
    {
        Positions=RestPositions;
        Normals=RestNormals;
        for (const FFlag& F : Flags)
        {
            TArray<FVector>& P=Positions[F.Section];
            TArray<FVector>& N=Normals[F.Section];
            for (int32 C=0; C<=Cols; ++C)
            {
                const double U=double(C)/Cols;
                // A travelling wave that grows towards the fly end, plus a slow flutter of the whole flag.
                const double Wave=(0.10+0.16*U)*U*FMath::Sin(U*2.6*UE_PI-T*5.3+F.Phase)
                                 +0.035*U*FMath::Sin(T*1.7+F.Phase*1.9);
                const double Arg=U*2.6*UE_PI-T*5.3+F.Phase;
                const double Slope=((0.10+0.32*U)*FMath::Sin(Arg)+(0.10+0.16*U)*U*2.6*UE_PI*FMath::Cos(Arg))/F.Width;
                const FVector Normal=(F.Side-F.Fly*FMath::Clamp(Slope,-2.0,2.0)).GetSafeNormal();
                for (int32 R=0; R<=Rows; ++R)
                {
                    const double V=double(R)/Rows;
                    const int32 I=F.First+C*(Rows+1)+R;
                    P[I]=F.Hoist+F.Fly*(100.0*F.Width*U)-FVector(0,0,100.0*(F.Height*V+0.05*U*U))+F.Side*(100.0*Wave);
                    N[I]=Normal;
                }
            }
        }
    }

    void Add(const FVector& Hoist,const FVector& WindDir,double Width,double Height,float Phase,int32 Finish)
    {
        const int32 Section=SectionFor(Finish);
        const FVector Fly=WindDir.GetSafeNormal2D();
        const FVector Side=FVector::CrossProduct(FVector::UpVector,Fly).GetSafeNormal();
        const int32 First=RestPositions[Section].Num();
        for (int32 C=0; C<=Cols; ++C)
            for (int32 R=0; R<=Rows; ++R)
            {
                RestPositions[Section].Add(Hoist+Fly*(100.0*Width*C/Cols)-FVector(0,0,100.0*Height*R/Rows));
                RestNormals[Section].Add(Side);
            }
        for (int32 C=0; C<Cols; ++C)
            for (int32 R=0; R<Rows; ++R)
            {
                const int32 A=First+C*(Rows+1)+R, B=A+1, D=A+(Rows+1), E=D+1;
                Indices[Section].Append({A,D,B,B,D,E, A,B,D,B,E,D}); // both sides
            }
        Flags.Add({Hoist,Fly,Side,Width,Height,Phase,Section,First});
    }
};

