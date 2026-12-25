
#pragma once

#include "CoreMinimal.h"
#include "PitCrewMesh.h"
#include "RoadPitDimensions.h"

// Animation-only clearance volumes. Never used for driving physics. The
// axes are taken from the recorded vehicle, not the pit lane's tangent.
namespace RacePitHull
{
    using RacePitCrew::FPose;
    struct FHull
    {
        FVector Origin, Fwd, Side, Up;
        bool bFormula;
        double AxleScale;
        const FRoadPitDimensions* Road=nullptr;
        FVector Local(FVector P) const
        {
            P-=Origin;
            return {P.Dot(Fwd),P.Dot(Side),P.Dot(Up)};
        }
        static double BoxGap(FVector P,FVector Lo,FVector Hi)
        {
            const FVector D=(P-(Lo+Hi)*.5).GetAbs()-(Hi-Lo)*.5;
            const FVector Outside(FMath::Max(0.,D.X),FMath::Max(0.,D.Y),FMath::Max(0.,D.Z));
            return Outside.Size()+FMath::Min(0.,FMath::Max3(D.X,D.Y,D.Z));
        }
        double Gap(FVector World,double Radius) const
        {
            const FVector P=Local(World);
            // Use a conservative union of sections, not one big box that
            // would fill the open space around the Formula nose and wings.
            double D=1000.;
            const auto Add=[&](FVector Min,FVector Max)
            {
                Min.X*=AxleScale; Max.X*=AxleScale;
                D=FMath::Min(D,BoxGap(P,Min,Max));
            };
            if(bFormula)
            {
                Add({-244,-53,0},{-121,53,29}); // diffuser
                Add({-125,-79,0},{118,79,16}); // floor
                Add({-126,-73,16},{37,73,53}); // sidepods
                Add({-230,-32,13},{56,32,75}); // chassis
                Add({-84,-26,62},{46,26,98}); // engine cover and halo
                Add({44,-30,7},{204,30,58}); // nose
                Add({198,-16,8},{286,16,48});
                Add({253,-98,3},{302,98,29}); // front wing and endplates
                Add({-246,-60,45},{-193,60,96}); // rear wing and pillars
                Add({28,-59,47},{49,59,69}); // mirrors
            }
            else if(Road)
            {
                // Road dimensions are read from the exact simulated vehicle spec.
                // These few conservative volumes protect the shell without filling the
                // GT3 rear-wing void or treating all road cars as the same coupe.
                const double F=Road->Wheelbase*.5+Road->FrontOverhang;
                const double R=Road->Wheelbase*.5+Road->RearOverhang;
                const double W=Road->Width*.5, H=Road->Height;
                const double Ride=FMath::Min(Road->Ride[0],Road->Ride[1]);
                Add({-R,-W*.92,Ride},{F,W*.92,H*.58});
                Add({-R*.90,-W,Ride},{F*.90,W,H*.65});
                Add({-R*.58,-W*.82,H*.51},{F*.57,W*.82,H*.88});
                Add({-R*.42,-W*.74,H*.78},{F*.31,W*.74,H});
                Add({F*.17,-W-17.,H*.65},{F*.36,W+17.,H*.79}); // mirror envelope
            }
            else
            {
                Add({-229,-103,13},{220,103,77}); // lower body and sills
                Add({-251,-91,15},{-214,91,83}); // rear bumper
                Add({210,-94,10},{259,94,73}); // front bumper
                Add({-193,-106,38},{-95,106,94}); // rear haunch
                Add({87,-105,38},{201,105,88}); // front haunch
                Add({-106,-84,69},{118,84,119}); // greenhouse shoulders
                Add({-93,-70,105},{75,70,137}); // upper greenhouse
                Add({33,-123,90},{97,123,111}); // mirrors
                Add({-247,-106,103},{-187,106,134}); // rear wing
            }
            return D-Radius;
        }

        double PoseGap(const FPose& P,bool bArms=true) const
        {
            const FVector L=Local(P.Pelvis);
            if(FMath::Abs(L.X)>410. || FMath::Abs(L.Y)>244.) return 1000.;
            double D=1000.;
            const auto J=[&](FVector V,double R){D=FMath::Min(D,Gap(V,R));};
            J(P.Pelvis,18.); J(P.Chest,21.); J(P.Head,14.);
            const auto Bone=[&](FVector A,FVector B,double R)
            {
                // Limit uncovered length to < 10 cm. Padding on the span
                // covers the radius lost between sampled points.
                const int32 N=FMath::Clamp(FMath::CeilToInt(FVector::Distance(A,B)/9.),2,12);
                for(int32 K=0;K<=N;++K) J(FMath::Lerp(A,B,double(K)/N),R);
            };
            Bone(P.Pelvis,P.Chest,17.5);
            for(int32 H=0;H<2;++H)
            {
                J(P.Foot[H]+P.Forward*6.,14.);
                Bone(P.Hip[H],P.Knee[H],10.5);
                Bone(P.Knee[H],P.Foot[H],8.);
                if(!bArms) continue;
                Bone(P.Shoulder[H],P.Elbow[H],8.7);
                Bone(P.Elbow[H],P.Hand[H],6.0);
                const FVector Aim=P.HandForward[H].IsNearlyZero() ?
                    (P.Hand[H]-P.Elbow[H]).GetSafeNormal() : P.HandForward[H].GetSafeNormal();
                J(P.Hand[H]+Aim*6.,6.6);
            }
            return D;
        }
    };
    inline FPose Translate(FPose P,FVector D)
    {
        P.Pelvis+=D; P.Chest+=D; P.Head+=D;
        for(int32 H=0;H<2;++H)
        {
            P.Shoulder[H]+=D; P.Elbow[H]+=D; P.Hand[H]+=D;
            P.Hip[H]+=D; P.Knee[H]+=D; P.Foot[H]+=D;
        }
        return P;
    }

    template<typename FAllowed>
    double Protect(FPose& P,const FHull& Hull,FVector Along,FVector Left,FAllowed Allowed,bool& bMoved)
    {
        constexpr double Margin=.8;
        double G=Hull.PoseGap(P);
        bMoved=false;
        if(G>=Margin) return G;
        const FPose Original=P;
        const FVector Local=Hull.Local(P.Pelvis);
        const FVector Out=Left*(Local.Y<0. ? -1. : 1.);
        const FVector End=Along*(Local.X<0. ? -1. : 1.);
        const FVector Dirs[]={Out,(Out+End).GetSafeNormal(),End,-End,
            (Out-End).GetSafeNormal()};
        // Fold the arms on their real shoulder side before giving ground.
        // The gun/air nozzle is positioned after this operation; hands do
        // not get attached to an inaccessible point inside a body panel.
        const auto Fold=[&](FPose Q,double W)
        {
            const FVector R=FVector::CrossProduct(FVector::UpVector,Q.Forward);
            for(int32 H=0;H<2;++H)
            {
                const FVector Away=(R*(H?1.:-1.)*.34+Out*.67-End*.12).GetSafeNormal();
                const FVector Elbow=Q.Shoulder[H]+Away*20.-FVector::UpVector*15.;
                const FVector Hand=Elbow+Q.Forward*12.+Away*9.-FVector::UpVector*11.;
                // Rotate the upper/lower directions separately. Blending
                // absolute joint positions shortened forearms by up to 13 cm
                // when a hand had to clear a sidepod.
                const auto Arc=[&](FVector From,FVector To)
                {
                    const double Length=From.Size();
                    const FQuat Turn=FQuat::FindBetweenNormals(From.GetSafeNormal(),To.GetSafeNormal());
                    return FQuat::Slerp(FQuat::Identity,Turn,W).RotateVector(From.GetSafeNormal())*Length;
                };
                const FVector Upper=Arc(Q.Elbow[H]-Q.Shoulder[H],Elbow-Q.Shoulder[H]);
                const FVector Lower=Arc(Q.Hand[H]-Q.Elbow[H],Hand-Elbow);
                Q.Elbow[H]=Q.Shoulder[H]+Upper;
                Q.Hand[H]=Q.Elbow[H]+Lower;
                Q.HandForward[H]=FMath::Lerp(Q.HandForward[H],Lower.GetSafeNormal(),W).GetSafeNormal();
            }
            return Q;
        };
        const auto Try=[&](FPose Q)
        {
            if(!Allowed(Q)) return false;
            const double Candidate=Hull.PoseGap(Q);
            if(Candidate>G) { P=Q; G=Candidate; bMoved=true; }
            return G>=Margin;
        };
        const double Root=Hull.PoseGap(Original,false);
        if(Root>=Margin)
            for(double W:{.13,.27,.44,.66,.85,1.}) if(Try(Fold(Original,W))) return G;
        for(double Cm:{3.,6.,10.,16.,23.,32.,43.,55.,70.,87.,108.})
            for(FVector D:Dirs)
            {
                const FPose Q=Translate(Original,D*Cm);
                if(Try(Q)) return G;
                if(Hull.PoseGap(Q,false)>=Margin)
                    for(double W:{.38,.74,1.0}) if(Try(Fold(Q,W))) return G;
            }
        return G;
    }
}
