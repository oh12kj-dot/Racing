#pragma once

#include "CoreMinimal.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

// Fictional trackside sponsors for the Aoyama Ring (presentation only). The names are invented for this
// app; none is a real company or a look-alike of one. Wordmarks are drawn from a 5x7 pixel font as flat
// rectangles in the existing opaque batches, so no texture or material cook is needed.
// Switched off (back to the plain fields of 2026-12-19) by -SimAppNoSponsorArt.
namespace VenueSponsors
{
    // Colour slots shared by the wall dressing (TrackMesh) and the facilities. Each caller maps a slot
    // to one of its own material sections.
    enum ESlot : uint8 { Blue, Red, Amber, White, Black, Yellow, Green, Orange, Purple, Teal, SlotCount };

    struct FSponsor
    {
        const TCHAR* Name; // upper case A-Z, 0-9, space, '-' and '&' only
        ESlot Field;       // background
        ESlot Ink;         // wordmark
        ESlot Accent;      // emblem beside the wordmark
        uint8 Emblem;      // 0 chevron, 1 disc, 2 bars, 3 diamond
    };

    constexpr FSponsor Sponsors[] = {
        {TEXT("VELKARO"),  Blue,   White,  Yellow, 0},
        {TEXT("MIZUHANE"), White,  Teal,   Blue,   1},
        {TEXT("TORVEX"),   Black,  Yellow, Red,    2},
        {TEXT("OKAZURA"),  Red,    White,  Black,  3},
        {TEXT("RINKAI"),   Green,  White,  Yellow, 0},
        {TEXT("SUNVARA"),  Yellow, Black,  Orange, 1},
        {TEXT("QUARRIX"),  Purple, White,  Teal,   2},
        {TEXT("HELIODA"),  Orange, White,  Black,  3},
        {TEXT("KESSARO"),  Teal,   White,  Black,  0},
        {TEXT("NOVAREI"),  Black,  White,  Red,    1},
    };
    constexpr int32 Count = UE_ARRAY_COUNT(Sponsors);

    inline const FSponsor& Pick(int32 Index)
    {
        const int32 I = Index % Count;
        return Sponsors[I < 0 ? I + Count : I];
    }

    inline bool Enabled()
    {
        static const bool bOn = !FParse::Param(FCommandLine::Get(), TEXT("SimAppNoSponsorArt"));
        return bOn;
    }

    // 5x7 glyph rows, top row first, bit 4 = leftmost column.
    inline const uint8* Glyph(TCHAR C)
    {
        static constexpr uint8 Letters[26][7] = {
            {14,17,17,31,17,17,17}, {30,17,17,30,17,17,30}, {14,17,16,16,16,17,14}, {30,17,17,17,17,17,30},
            {31,16,16,30,16,16,31}, {31,16,16,30,16,16,16}, {14,17,16,23,17,17,14}, {17,17,17,31,17,17,17},
            {31,4,4,4,4,4,31},      {7,2,2,2,2,18,12},      {17,18,20,24,20,18,17}, {16,16,16,16,16,16,31},
            {17,27,21,21,17,17,17}, {17,25,25,21,19,19,17}, {14,17,17,17,17,17,14}, {30,17,17,30,16,16,16},
            {14,17,17,17,21,18,13}, {30,17,17,30,20,18,17}, {15,16,16,14,1,1,30},   {31,4,4,4,4,4,4},
            {17,17,17,17,17,17,14}, {17,17,17,17,17,10,4},  {17,17,17,21,21,21,10}, {17,17,10,4,10,17,17},
            {17,17,10,4,4,4,4},     {31,1,2,4,8,16,31},
        };
        static constexpr uint8 Digits[10][7] = {
            {14,17,19,21,25,17,14}, {4,12,4,4,4,4,14}, {14,17,1,2,4,8,31}, {30,1,1,14,1,1,30},
            {2,6,10,18,31,2,2}, {31,16,30,1,1,17,14}, {6,8,16,30,17,17,14}, {31,1,2,4,8,8,8},
            {14,17,17,14,17,17,14}, {14,17,17,15,1,2,12},
        };
        static constexpr uint8 Dash[7] = {0,0,0,31,0,0,0};
        static constexpr uint8 Amp[7] = {12,18,20,8,21,18,13};
        if (C >= TEXT('A') && C <= TEXT('Z')) { return Letters[C - TEXT('A')]; }
        if (C >= TEXT('0') && C <= TEXT('9')) { return Digits[C - TEXT('0')]; }
        if (C == TEXT('-')) { return Dash; }
        if (C == TEXT('&')) { return Amp; }
        return nullptr; // space and anything else: an empty cell
    }

    inline int32 Length(const TCHAR* Text)
    {
        int32 N = 0;
        while (Text[N] != 0) { ++N; }
        return N;
    }

    // Width of a wordmark in pixels (6 per cell, no trailing gap).
    inline int32 PixelWidth(const TCHAR* Text) { return FMath::Max(0, Length(Text) * 6 - 1); }

    // Emits the wordmark as horizontal runs. Rect(X0, X1, Z0, Z1) is in text space: X from the left edge as
    // the viewer reads it, Z up from the baseline, both in units of Pixel.
    template<class Emit>
    void Wordmark(const TCHAR* Text, double Pixel, Emit&& Rect)
    {
        for (int32 C = 0; Text[C] != 0; ++C)
        {
            const uint8* Rows = Glyph(Text[C]);
            if (!Rows) { continue; }
            for (int32 R = 0; R < 7; ++R)
                for (int32 I = 0; I < 5;)
                {
                    if (!(Rows[R] & (16u >> I))) { ++I; continue; }
                    const int32 Start = I;
                    do { ++I; } while (I < 5 && (Rows[R] & (16u >> I)));
                    const double Z = (6 - R) * Pixel;
                    Rect((C * 6 + Start) * Pixel, (C * 6 + I) * Pixel, Z, Z + Pixel);
                }
        }
    }

    // A small emblem in a Size x Size square, same text-space convention as Wordmark.
    template<class Emit>
    void Emblem(uint8 Kind, double Size, Emit&& Rect)
    {
        const double P = Size / 7.0;
        switch (Kind % 4)
        {
        case 0: // chevron, pointing right
            for (int32 R = 0; R < 7; ++R)
            {
                const int32 X = 3 - FMath::Abs(3 - R);
                Rect((X + 1) * P, (X + 3) * P, (6 - R) * P, (7 - R) * P);
            }
            break;
        case 1: // disc
            for (int32 R = 0; R < 7; ++R)
            {
                const int32 Half = R == 0 || R == 6 ? 1 : (R == 1 || R == 5 ? 2 : 3);
                Rect((3 - Half) * P, (4 + Half) * P, (6 - R) * P, (7 - R) * P);
            }
            break;
        case 2: // three slanted bars
            for (int32 B = 0; B < 3; ++B)
                for (int32 R = 0; R < 7; ++R)
                    Rect((B * 2.4 + R * 0.25) * P, (B * 2.4 + R * 0.25 + 1.4) * P, R * P, (R + 1) * P);
            break;
        default: // diamond
            for (int32 R = 0; R < 7; ++R)
            {
                const int32 Half = 3 - FMath::Abs(3 - R);
                Rect((3 - Half) * P, (4 + Half) * P, (6 - R) * P, (7 - R) * P);
            }
            break;
        }
    }

    // Lays out emblem + wordmark centred in a W x H panel (metres). Each callback gets panel-space metres:
    // Rect(Slot, X0, X1, Z0, Z1) with X from the viewer's left edge of the panel and Z from its bottom.
    // The field itself is not emitted. Returns false when the panel is too small for a legible mark.
    template<class Emit>
    bool Layout(const FSponsor& Sponsor, double W, double H, double MaxLetter, Emit&& Rect)
    {
        const int32 Pixels = PixelWidth(Sponsor.Name);
        if (Pixels <= 0 || W <= 0.0 || H <= 0.0) { return false; }
        // Emblem is 7 pixels plus a 3 pixel gap in front of the wordmark.
        const double Pixel = FMath::Min3(MaxLetter / 7.0, 0.80 * H / 7.0, 0.86 * W / (Pixels + 10));
        if (Pixel < 0.012) { return false; }
        const double Total = (Pixels + 10) * Pixel;
        const double X0 = 0.5 * (W - Total), Z0 = 0.5 * (H - 7.0 * Pixel);
        Emblem(Sponsor.Emblem, 7.0 * Pixel, [&](double A, double B, double C, double D)
            { Rect(Sponsor.Accent, X0 + A, X0 + B, Z0 + C, Z0 + D); });
        const double TX = X0 + 10.0 * Pixel;
        Wordmark(Sponsor.Name, Pixel, [&](double A, double B, double C, double D)
            { Rect(Sponsor.Ink, TX + A, TX + B, Z0 + C, Z0 + D); });
        return true;
    }
}
