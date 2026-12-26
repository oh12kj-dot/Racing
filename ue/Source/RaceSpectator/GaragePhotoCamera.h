#pragma once

#include "CoreMinimal.h"
#include "Math/RotationMatrix.h"

// Values in the photo table: X forward, Y toward the right of a front
// photograph, Z up. The garage shell has UE right, so negate Y at this boundary.
struct FGaragePhotoCamera
{
    bool bEnabled = false;
    bool bOrtho = false;
    int32 Width = 0, Height = 0;
    double OrthoWidthCm = 0., FocalPx = 0.;
    FVector2D PrincipalPx = FVector2D::ZeroVector;
    FVector Eye = FVector::ZeroVector;
    FRotator Rotation = FRotator::ZeroRotator;

    bool Parse(const FString& Text)
    {
        TArray<FString> Fields;
        Text.ParseIntoArray(Fields, TEXT(","), false);
        if (Fields.IsEmpty()) return false;
        const FString& View = Fields[0];
        bOrtho = View == TEXT("front") || View == TEXT("side") || View == TEXT("rear");
        if ((!bOrtho && View != TEXT("persp")) || Fields.Num() != (bOrtho ? 4 : 12))
            return false;
        if (!LexTryParseString(Width, *Fields[1]) || !LexTryParseString(Height, *Fields[2])
            || Width < 320 || Width > 8192 || Height < 320 || Height > 8192)
            return false;
        double Values[9] = {};
        for (int32 Index = 3; Index < Fields.Num(); ++Index)
        {
            if (!LexTryParseString(Values[Index-3], *Fields[Index])
                || !FMath::IsFinite(Values[Index-3]))
                return false;
        }
        const FVector Target(0., 0., 70.);
        PrincipalPx = FVector2D(Width * .5, Height * .5);
        if (bOrtho)
        {
            OrthoWidthCm = Values[0];
            if (OrthoWidthCm < 250. || OrthoWidthCm > 2000.) return false;
            const FVector Direction = View == TEXT("front") ? FVector::ForwardVector
                : View == TEXT("rear") ? -FVector::ForwardVector : -FVector::RightVector;
            Eye = Target + Direction * 800.;
            Rotation = (-Direction).Rotation();
        }
        else
        {
            // Same angular and principal-point formulation as check_numbers.py.
            const double Yaw = FMath::DegreesToRadians(Values[0]);
            const double Pitch = FMath::DegreesToRadians(Values[1]);
            const double Roll = FMath::DegreesToRadians(Values[2]);
            const double Distance = Values[3];
            FocalPx = Distance * Values[4];
            const FVector2D Origin(Values[5], Values[6]);
            PrincipalPx = FVector2D(Values[7], Values[8]);
            if (Distance < 250. || Distance > 100000. || FocalPx < Width * .25 || FocalPx > Width * 50.
                || !FMath::IsFinite(FocalPx) || FMath::Abs(Values[1]) > 89.9
                || !FMath::IsWithinInclusive(PrincipalPx.X, 0., double(Width))
                || !FMath::IsWithinInclusive(PrincipalPx.Y, 0., double(Height))
                || FVector2D::Distance(Origin, PrincipalPx) > FocalPx)
                return false;
            const double A = FMath::Cos(Yaw), B = FMath::Sin(Yaw);
            const double C = FMath::Cos(Pitch), D = FMath::Sin(Pitch);
            const FVector Look(-A*C, B*C, -D);
            const FVector Right(-B, -A, 0.), Down(A*D, -B*D, -C);
            const FVector RolledRight = Right*FMath::Cos(Roll) - Down*FMath::Sin(Roll);
            const FVector RolledDown = Right*FMath::Sin(Roll) + Down*FMath::Cos(Roll);
            const FVector Ray = FVector(Origin.X-PrincipalPx.X, Origin.Y-PrincipalPx.Y, FocalPx).GetSafeNormal();
            const FVector OpticalAxis = Look*Ray.Z - RolledRight*Ray.X - RolledDown*Ray.Y;
            const FVector OpticalDown = RolledDown + Ray.Y*(Look -
                (RolledRight*Ray.X + RolledDown*Ray.Y)/(1.+Ray.Z));
            Eye = Target - Distance*Look;
            Rotation = FRotationMatrix::MakeFromXZ(OpticalAxis, -OpticalDown).Rotator();
        }
        bEnabled = true;
        return true;
    }
};
