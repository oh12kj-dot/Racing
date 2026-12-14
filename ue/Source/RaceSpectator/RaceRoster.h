#pragma once

// Entry list for the broadcast (immersion idea 6, 2026-12-13): a made-up driver, team and nation per
// car. Display only: nothing here reaches the sim, the recording or the classification, so race results
// cannot change. Every name was invented for this app and is not meant to resemble a real person or team.
// The liveries live here too, so the tower stripe, the helmets and the car paint share one table.

#include "CoreMinimal.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

namespace RaceRoster
{
	// Per-car liveries (Phase 10, user request 2026-12-09): every car its own body and accent colour, so
	// a viewer can tell the 24 cars apart. sRGB, body then accent; neighbouring ids differ in hue.
	struct FLivery { FColor Body; FColor Accent; };
	inline const FLivery Liveries[] = {
		{FColor(0x1F, 0x4E, 0xB4), FColor(0xF2, 0xC2, 0x1B)}, {FColor(0xC8, 0x10, 0x2E), FColor(0xF5, 0xF5, 0xF5)},
		{FColor(0x0E, 0x8A, 0x6E), FColor(0x10, 0x10, 0x10)}, {FColor(0xF5, 0x82, 0x0A), FColor(0x1A, 0x2A, 0x5A)},
		{FColor(0xEE, 0xEE, 0xEA), FColor(0xC8, 0x10, 0x2E)}, {FColor(0x14, 0x14, 0x16), FColor(0xE8, 0xD2, 0x2A)},
		{FColor(0x6A, 0x2C, 0x91), FColor(0xF0, 0xF0, 0xF0)}, {FColor(0x9B, 0xC5, 0x3D), FColor(0x12, 0x12, 0x12)},
		{FColor(0x8C, 0x0F, 0x1E), FColor(0xD4, 0xAF, 0x37)}, {FColor(0x26, 0xA6, 0xD9), FColor(0xF5, 0x5A, 0x0A)},
		{FColor(0xF2, 0xD0, 0x1B), FColor(0x14, 0x30, 0x80)}, {FColor(0x3B, 0x3F, 0x46), FColor(0x2E, 0xD1, 0xC4)},
		{FColor(0xE0, 0x4A, 0x8F), FColor(0x1C, 0x1C, 0x1C)}, {FColor(0x0B, 0x2A, 0x5B), FColor(0xE0, 0x1B, 0x24)},
		{FColor(0x2F, 0x6B, 0x2F), FColor(0xF0, 0xE6, 0xC8)}, {FColor(0xB8, 0xBC, 0xC2), FColor(0x0A, 0x5C, 0xC8)},
		{FColor(0xD9, 0x5D, 0x1F), FColor(0xF2, 0xF2, 0xF2)}, {FColor(0x16, 0x8F, 0xA8), FColor(0xF2, 0xC2, 0x1B)},
		{FColor(0x5C, 0x1A, 0x1A), FColor(0xE8, 0xE8, 0xE8)}, {FColor(0x7F, 0xD1, 0x3B), FColor(0x5A, 0x1E, 0x8C)},
		{FColor(0xF4, 0xF1, 0xE6), FColor(0x0E, 0x8A, 0x6E)}, {FColor(0x2A, 0x2A, 0x6E), FColor(0xF5, 0x82, 0x0A)},
		{FColor(0xC9, 0xA2, 0x27), FColor(0x14, 0x14, 0x16)}, {FColor(0xA3, 0x1F, 0x6B), FColor(0x26, 0xA6, 0xD9)},
	};

	inline const FLivery& LiveryOf(int32 Car)
	{
		return Liveries[(Car < 0 ? 0 : Car) % UE_ARRAY_COUNT(Liveries)];
	}

	// A simplified national flag: enough for a 18x12 px chip in the tower.
	enum class EFlag : uint8
	{
		Vertical3,   // three vertical bands A | B | C
		Horizontal3, // three horizontal bands A / B / C (top to bottom)
		Disc,        // field A with a centred disc B
		NordicCross, // field A, cross B, optional inner cross C (C == B for a plain cross)
	};

	struct FNation
	{
		const TCHAR* Code; // three letters, shown beside the flag
		EFlag Kind;
		FColor A, B, C;
	};

	namespace Nations
	{
		inline const FColor Red(0xC8, 0x10, 0x2E), White(0xF4, 0xF4, 0xF4), Blue(0x00, 0x2F, 0x87);
		inline const FNation JPN{TEXT("JPN"), EFlag::Disc, White, FColor(0xBC, 0x00, 0x2D), White};
		inline const FNation NOR{TEXT("NOR"), EFlag::NordicCross, FColor(0xBA, 0x0C, 0x2F), White, FColor(0x00, 0x20, 0x5B)};
		inline const FNation ITA{TEXT("ITA"), EFlag::Vertical3, FColor(0x00, 0x92, 0x46), White, FColor(0xCE, 0x2B, 0x37)};
		inline const FNation FRA{TEXT("FRA"), EFlag::Vertical3, FColor(0x00, 0x23, 0x95), White, FColor(0xED, 0x29, 0x39)};
		inline const FNation DEU{TEXT("DEU"), EFlag::Horizontal3, FColor(0x10, 0x10, 0x10), FColor(0xDD, 0x00, 0x00), FColor(0xFF, 0xCE, 0x00)};
		inline const FNation ESP{TEXT("ESP"), EFlag::Horizontal3, FColor(0xAA, 0x15, 0x1B), FColor(0xF1, 0xBF, 0x00), FColor(0xAA, 0x15, 0x1B)};
		inline const FNation DNK{TEXT("DNK"), EFlag::NordicCross, FColor(0xC8, 0x10, 0x2E), White, White};
		inline const FNation NLD{TEXT("NLD"), EFlag::Horizontal3, FColor(0xAE, 0x1C, 0x28), White, FColor(0x21, 0x46, 0x8B)};
		inline const FNation SWE{TEXT("SWE"), EFlag::NordicCross, FColor(0x00, 0x6A, 0xA7), FColor(0xFE, 0xCC, 0x00), FColor(0xFE, 0xCC, 0x00)};
		inline const FNation AUT{TEXT("AUT"), EFlag::Horizontal3, FColor(0xC8, 0x10, 0x2E), White, FColor(0xC8, 0x10, 0x2E)};
		inline const FNation BEL{TEXT("BEL"), EFlag::Vertical3, FColor(0x10, 0x10, 0x10), FColor(0xFD, 0xDA, 0x24), FColor(0xEF, 0x33, 0x40)};
		inline const FNation FIN{TEXT("FIN"), EFlag::NordicCross, White, FColor(0x00, 0x2F, 0x6C), FColor(0x00, 0x2F, 0x6C)};
		inline const FNation ARG{TEXT("ARG"), EFlag::Horizontal3, FColor(0x74, 0xAC, 0xDF), White, FColor(0x74, 0xAC, 0xDF)};
		inline const FNation IRL{TEXT("IRL"), EFlag::Vertical3, FColor(0x16, 0x9B, 0x62), White, FColor(0xFF, 0x88, 0x3E)};
		inline const FNation HUN{TEXT("HUN"), EFlag::Horizontal3, FColor(0xCE, 0x29, 0x39), White, FColor(0x47, 0x70, 0x50)};
		inline const FNation ROU{TEXT("ROU"), EFlag::Vertical3, FColor(0x00, 0x2B, 0x7F), FColor(0xFC, 0xD1, 0x16), FColor(0xCE, 0x11, 0x26)};
		inline const FNation MEX{TEXT("MEX"), EFlag::Vertical3, FColor(0x00, 0x68, 0x47), White, FColor(0xCE, 0x11, 0x26)};
		inline const FNation EST{TEXT("EST"), EFlag::Horizontal3, FColor(0x00, 0x72, 0xCE), FColor(0x10, 0x10, 0x10), White};
		inline const FNation PER{TEXT("PER"), EFlag::Vertical3, FColor(0xD9, 0x10, 0x23), White, FColor(0xD9, 0x10, 0x23)};
	}

	struct FEntry
	{
		const TCHAR* First;
		const TCHAR* Last;   // shown upper-case on the tower
		const TCHAR* LastJa; // katakana, for the Japanese subtitles
		const TCHAR* Team;
		const FNation* Nation;
	};

	// Index = car id (car number - 1). Ids 3, 8, 13, 19 and 23 carry the women's radio voice
	// (RaceAudio LoadVoiceCast), so those entries are women.
	inline const FEntry Entries[] = {
		{TEXT("Haruto"),    TEXT("Takahashi"),   TEXT("タカハシ"),     TEXT("Azure Kite Racing"),        &Nations::JPN},
		{TEXT("Elias"),     TEXT("Brandvold"),  TEXT("ブランヴォル"),  TEXT("Crimson Ledger Motorsport"), &Nations::NOR},
		{TEXT("Matteo"),    TEXT("Fioravelli"), TEXT("フィオラヴェリ"), TEXT("Verdant Arc Racing"),       &Nations::ITA},
		{TEXT("Camille"),   TEXT("Roussande"),  TEXT("ルサンド"),     TEXT("Ember Coast GT"),           &Nations::FRA},
		{TEXT("Jonas"),     TEXT("Feldkamper"), TEXT("フェルトカンパー"), TEXT("Polar Line Racing"),     &Nations::DEU},
		{TEXT("Diego"),     TEXT("Valderriba"), TEXT("バルデリバ"),   TEXT("Night Comet Team"),         &Nations::ESP},
		{TEXT("Aksel"),     TEXT("Ostervang"),  TEXT("エスターヴァン"), TEXT("Violet Meridian GT"),     &Nations::DNK},
		{TEXT("Sem"),       TEXT("Van Doornik"), TEXT("ファンドールニク"), TEXT("Lime Circuit Works"),   &Nations::NLD},
		{TEXT("Ingrid"),    TEXT("Solberget"),  TEXT("ソルベリエット"), TEXT("Garnet Crown Racing"),    &Nations::SWE},
		{TEXT("Tobias"),    TEXT("Kreidlhof"),  TEXT("クライドルホフ"), TEXT("Skyline Tide Racing"),    &Nations::AUT},
		{TEXT("Lucas"),     TEXT("Bergamont"),  TEXT("ベルガモン"),   TEXT("Sunvane Motorsport"),       &Nations::BEL},
		{TEXT("Oskari"),    TEXT("Lindqvarn"),  TEXT("リンドクヴァルン"), TEXT("Graphite Teal GT"),      &Nations::FIN},
		{TEXT("Rafael"),    TEXT("Quinteras"),  TEXT("キンテラス"),   TEXT("Rose Static Racing"),       &Nations::ARG},
		{TEXT("Mio"),       TEXT("Nakamura"),     TEXT("ナカムラ"),       TEXT("Deep Harbor Racing"),       &Nations::JPN},
		{TEXT("Cillian"),   TEXT("Dorrance"),   TEXT("ドランス"),     TEXT("Forest Pennant Racing"),    &Nations::IRL},
		{TEXT("Bence"),     TEXT("Halmosi"),    TEXT("ハルモシ"),     TEXT("Silver Current GT"),        &Nations::HUN},
		{TEXT("Andrei"),    TEXT("Valcescu"),   TEXT("ヴァルチェスク"), TEXT("Copper Dawn Racing"),     &Nations::ROU},
		{TEXT("Kenta"),     TEXT("Hayashi"),   TEXT("ハヤシ"),     TEXT("Lagoon Spark Racing"),      &Nations::JPN},
		{TEXT("Nils"),      TEXT("Askeby"),     TEXT("アスケビー"),   TEXT("Oxblood Works"),            &Nations::DNK},
		{TEXT("Lena"),      TEXT("Vossberger"), TEXT("フォスベルガー"), TEXT("Neon Fern Racing"),       &Nations::DEU},
		{TEXT("Gaspard"),   TEXT("Duvernelle"), TEXT("デュヴェルネル"), TEXT("Ivory Wave GT"),          &Nations::FRA},
		{TEXT("Emiliano"),  TEXT("Carranzo"),   TEXT("カランソ"),     TEXT("Midnight Flare Racing"),    &Nations::MEX},
		{TEXT("Karl"),      TEXT("Tammsaluk"),  TEXT("タムサルク"),   TEXT("Gilded Hornet Racing"),     &Nations::EST},
		{TEXT("Valentina"), TEXT("Ocampera"),   TEXT("オカンペラ"),   TEXT("Magenta Drift Racing"),     &Nations::PER},
	};
	static_assert(UE_ARRAY_COUNT(Entries) == 24, "one entry per car");
	static_assert(UE_ARRAY_COUNT(Liveries) == 24, "one livery per car");

	// -SimAppNoRoster turns the names off; the broadcast then reads car numbers only, as before.
	inline bool Enabled()
	{
		static const bool bOff = FParse::Param(FCommandLine::Get(), TEXT("SimAppNoRoster"));
		return !bOff;
	}

	inline const FEntry* Find(int32 Car)
	{
		return Enabled() && Car >= 0 && Car < int32(UE_ARRAY_COUNT(Entries)) ? &Entries[Car] : nullptr;
	}

	// "TAKAHASHI" for the tower and banners.
	inline FString Surname(int32 Car)
	{
		const FEntry* E = Find(Car);
		return E ? FString(E->Last).ToUpper() : FString();
	}

	// "#1 TAKAHASHI", or "#1" with the roster off.
	inline FString Label(int32 Car)
	{
		const FString Name = Surname(Car);
		return Name.IsEmpty() ? FString::Printf(TEXT("#%d"), Car + 1) : FString::Printf(TEXT("#%d %s"), Car + 1, *Name);
	}

	// "#1  H. TAKAHASHI  JPN  /  Azure Kite Racing" for the grid introduction.
	inline FString Introduce(int32 Car)
	{
		const FEntry* E = Find(Car);
		if (!E) return FString::Printf(TEXT("#%d"), Car + 1);
		return FString::Printf(TEXT("#%d   %c. %s   %s   /   %s"), Car + 1, E->First[0],
			*FString(E->Last).ToUpper(), E->Nation->Code, E->Team);
	}

	// Subtitle tags: "#14 Nakamura" in English, "14号車 ナカムラ" in Japanese.
	inline FString SubtitleEn(int32 Car)
	{
		const FEntry* E = Find(Car);
		return E ? FString::Printf(TEXT("#%d %s"), Car + 1, E->Last) : FString::Printf(TEXT("#%d"), Car + 1);
	}

	inline FString SubtitleJa(int32 Car)
	{
		const FEntry* E = Find(Car);
		return E ? FString::Printf(TEXT("%d号車 %s"), Car + 1, E->LastJa) : FString::Printf(TEXT("%d号車"), Car + 1);
	}

	// Team radio crew (December 2026, idea 7): one of three engineer and driver voice sets, so neighbouring
	// teams do not share voices. Fixed per car, voices only; the gender draw in FRaceAudio is unchanged.
	inline constexpr int32 RadioCrews = 3;
	inline int32 RadioCrewOf(int32 Car)
	{
		return (Car < 0 ? 0 : Car) % RadioCrews;
	}
}
