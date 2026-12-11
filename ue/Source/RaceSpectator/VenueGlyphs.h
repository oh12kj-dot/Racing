#pragma once

#include "CoreMinimal.h"

// Asset-free seven-segment numbers. Each callback gets a rectangle in text space.
template<class Emit>
void VenueDigits(int32 Number,int32 Minimum,double Height,Emit&& Rect)
{
    const FString Digits=Minimum==2 ? FString::Printf(TEXT("%02d"),Number) : FString::FromInt(Number);
    constexpr uint8 Masks[] = {0x3f,0x06,0x5b,0x4f,0x66,0x6d,0x7d,0x07,0x7f,0x6f};
    constexpr double Seg[7][4] = {
        {0.10,0.90,0.50,1.0}, {0.42,0.51,0.53,0.91}, {0.42,0.10,0.53,0.48},
        {0.10,0.0,0.50,0.1}, {0.07,0.10,0.18,0.48}, {0.07,0.51,0.18,0.91},
        {0.11,0.45,0.49,0.55}
    };
    for (int32 I=0; I<Digits.Len(); ++I)
    {
        const int32 D=Digits[I]-TEXT('0');
        if (D<0 || D>9) { continue; }
        const double X=(I-(Digits.Len()-1)*0.5)*0.71-0.30;
        for (int32 J=0; J<7; ++J)
            if ((Masks[D] & (1u<<J))!=0)
                Rect((X+Seg[J][0])*Height,(X+Seg[J][2])*Height,
                     (Seg[J][1]-0.5)*Height,(Seg[J][3]-0.5)*Height);
    }
}
