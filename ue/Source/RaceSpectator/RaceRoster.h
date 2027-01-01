#pragma once

// Entry list for the broadcast (immersion idea 6, 2026-12-13): a driver, team and nation per car.
// Display only: nothing here reaches the sim, the recording or the classification, so race results
// cannot change. Driver names are the common given names and surnames of each nation (user request,
// 2026-12-15): ordinary names carried by very many people, not specific real persons. At every race
// start SetSeed() draws 24 distinct surnames from the pool below, seeded by the race seed, so each
// race fields a partly different set of drivers and the assignment of names to cars changes; a given
// -SimAppSeed= always reproduces the same field. Every nation has four surnames in the pool (2026-12-16),
// so the draw favors no nation over another. Teams stay fixed per car.
// The liveries live here too, so the tower stripe, the helmets and the car paint share one table.

#include "CoreMinimal.h"
#include "SimAppOptions.h"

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
		{FColor(0x5C, 0x1A, 0x1A), FColor(0xE8, 0xE8, 0xE8)}, {FColor(0x00, 0xC8, 0x53), FColor(0x5A, 0x1E, 0x8C)},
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
		Taegeuk,     // field A with a centred disc, upper half B and lower half C (Korea)
		StripesCanton, // horizontal stripes A/B with a canton C at top left (USA)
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
		// Simplified chips for the nations the name pool (below) draws from.
		inline const FNation USA{TEXT("USA"), EFlag::StripesCanton, FColor(0xB2, 0x22, 0x34), White, FColor(0x3C, 0x3B, 0x6E)};
		inline const FNation POL{TEXT("POL"), EFlag::Horizontal3, White, FColor(0xDC, 0x14, 0x3C), FColor(0xDC, 0x14, 0x3C)};
		inline const FNation POR{TEXT("POR"), EFlag::Vertical3, FColor(0x04, 0x6A, 0x38), FColor(0xDA, 0x29, 0x1C), FColor(0xDA, 0x29, 0x1C)};
		inline const FNation KOR{TEXT("KOR"), EFlag::Taegeuk, White, FColor(0xCD, 0x2E, 0x3A), FColor(0x00, 0x47, 0xA0)};
		inline const FNation IND{TEXT("IND"), EFlag::Horizontal3, FColor(0xFF, 0x99, 0x33), White, FColor(0x13, 0x88, 0x08)};
	}

	struct FEntry
	{
		const TCHAR* First;
		const TCHAR* Last;   // shown upper-case on the tower
		const TCHAR* LastJa; // katakana, for the Japanese subtitles
		const TCHAR* Team;
		const FNation* Nation;
	};

	// Common surnames of each nation, with a common male and female given name and the katakana
	// reading for the Japanese subtitles (user request, 2026-12-15). ASCII spellings only: the
	// spoken callouts are rendered from these strings, and diacritics would be read out literally.
	// Keep render_race_speech.py's POOL in step (same order = pool index used by the callout bank).
	struct FPoolEntry
	{
		const TCHAR* Last;
		const TCHAR* LastJa; // katakana, for the Japanese subtitles
		const TCHAR* FirstM;
		const TCHAR* FirstF;
		const FNation* Nation;
	};

	inline const FPoolEntry Pool[] = {
		{TEXT("Tanaka"),     TEXT("タナカ"),        TEXT("Ren"),      TEXT("Yui"),      &Nations::JPN},
		{TEXT("Suzuki"),     TEXT("スズキ"),        TEXT("Kenta"),    TEXT("Hana"),     &Nations::JPN},
		{TEXT("Yamamoto"),   TEXT("ヤマモト"),      TEXT("Sota"),     TEXT("Aoi"),      &Nations::JPN},
		{TEXT("Smith"),      TEXT("スミス"),        TEXT("James"),    TEXT("Emma"),     &Nations::USA},
		{TEXT("Johnson"),    TEXT("ジョンソン"),    TEXT("Liam"),     TEXT("Olivia"),   &Nations::USA},
		{TEXT("Williams"),   TEXT("ウィリアムズ"),  TEXT("Noah"),     TEXT("Ava"),      &Nations::USA},
		{TEXT("Brown"),      TEXT("ブラウン"),      TEXT("Ethan"),    TEXT("Sophia"),   &Nations::USA},
		{TEXT("Schneider"),  TEXT("シュナイダー"),  TEXT("Jonas"),    TEXT("Emilia"),   &Nations::DEU},
		{TEXT("Fischer"),    TEXT("フィッシャー"),  TEXT("Leon"),     TEXT("Johanna"),  &Nations::DEU},
		{TEXT("Weber"),      TEXT("ヴェーバー"),    TEXT("Finn"),     TEXT("Lena"),     &Nations::DEU},
		{TEXT("Hoffmann"),   TEXT("ホフマン"),      TEXT("Paul"),     TEXT("Marie"),    &Nations::DEU},
		{TEXT("Martin"),     TEXT("マルタン"),      TEXT("Hugo"),     TEXT("Jade"),     &Nations::FRA},
		{TEXT("Bernard"),    TEXT("ベルナール"),    TEXT("Louis"),    TEXT("Emma"),     &Nations::FRA},
		{TEXT("Dubois"),     TEXT("デュボワ"),      TEXT("Jules"),    TEXT("Chloe"),    &Nations::FRA},
		{TEXT("Moreau"),     TEXT("モロー"),        TEXT("Raphael"),  TEXT("Adele"),    &Nations::FRA},
		{TEXT("Rossi"),      TEXT("ロッシ"),        TEXT("Lorenzo"),  TEXT("Giulia"),   &Nations::ITA},
		{TEXT("Russo"),      TEXT("ルッソ"),        TEXT("Matteo"),   TEXT("Sofia"),    &Nations::ITA},
		{TEXT("Ferrari"),    TEXT("フェラーリ"),    TEXT("Alessandro"),TEXT("Chiara"),  &Nations::ITA},
		{TEXT("Greco"),      TEXT("グレコ"),        TEXT("Marco"),    TEXT("Federica"), &Nations::ITA},
		{TEXT("Garcia"),     TEXT("ガルシア"),      TEXT("Javier"),   TEXT("Lucia"),    &Nations::ESP},
		{TEXT("Rodriguez"),  TEXT("ロドリゲス"),    TEXT("Manuel"),   TEXT("Maria"),    &Nations::ESP},
		{TEXT("Gonzalez"),   TEXT("ゴンサレス"),    TEXT("Carlos"),   TEXT("Sofia"),    &Nations::ESP},
		{TEXT("Lopez"),      TEXT("ロペス"),        TEXT("Miguel"),   TEXT("Carmen"),   &Nations::ESP},
		{TEXT("Hansen"),     TEXT("ハンセン"),      TEXT("Elias"),    TEXT("Ingrid"),   &Nations::NOR},
		{TEXT("Larsen"),     TEXT("ラーセン"),      TEXT("Aksel"),    TEXT("Nora"),     &Nations::NOR},
		{TEXT("Olsen"),      TEXT("オルセン"),      TEXT("Magnus"),   TEXT("Emilie"),   &Nations::NOR},
		{TEXT("Andersson"),  TEXT("アンデション"),  TEXT("Erik"),     TEXT("Elin"),     &Nations::SWE},
		{TEXT("Johansson"),  TEXT("ヨハンソン"),    TEXT("Oscar"),    TEXT("Alice"),    &Nations::SWE},
		{TEXT("Karlsson"),   TEXT("カールソン"),    TEXT("Hugo"),     TEXT("Maja"),     &Nations::SWE},
		{TEXT("Nielsen"),    TEXT("ニールセン"),    TEXT("Lucas"),    TEXT("Freja"),    &Nations::DNK},
		{TEXT("Pedersen"),   TEXT("ペダーセン"),    TEXT("Noah"),     TEXT("Ida"),      &Nations::DNK},
		{TEXT("Jensen"),     TEXT("イェンセン"),    TEXT("Oliver"),   TEXT("Clara"),    &Nations::DNK},
		{TEXT("Korhonen"),   TEXT("コルホネン"),    TEXT("Eero"),     TEXT("Aino"),     &Nations::FIN},
		{TEXT("Virtanen"),   TEXT("ヴィルタネン"),  TEXT("Onni"),     TEXT("Elli"),     &Nations::FIN},
		{TEXT("Makinen"),    TEXT("マキネン"),      TEXT("Leevi"),    TEXT("Sofia"),    &Nations::FIN},
		{TEXT("De Jong"),    TEXT("デ・ヨング"),    TEXT("Sem"),      TEXT("Sophie"),   &Nations::NLD},
		{TEXT("Bakker"),     TEXT("バッカー"),      TEXT("Milan"),    TEXT("Julia"),    &Nations::NLD},
		{TEXT("Janssen"),    TEXT("ヤンセン"),      TEXT("Lucas"),    TEXT("Emma"),     &Nations::NLD},
		{TEXT("Nowak"),      TEXT("ノヴァク"),      TEXT("Antoni"),   TEXT("Zofia"),    &Nations::POL},
		{TEXT("Kowalski"),   TEXT("コヴァルスキ"),  TEXT("Jakub"),    TEXT("Aleksandra"),&Nations::POL},
		{TEXT("Wisniewski"), TEXT("ヴィスニェフスキ"),TEXT("Szymon"),  TEXT("Hanna"),    &Nations::POL},
		{TEXT("Silva"),      TEXT("シルヴァ"),      TEXT("Martim"),   TEXT("Maria"),    &Nations::POR},
		{TEXT("Santos"),     TEXT("サントス"),      TEXT("Francisco"),TEXT("Ines"),     &Nations::POR},
		{TEXT("Ferreira"),   TEXT("フェレイラ"),    TEXT("Joao"),     TEXT("Beatriz"),  &Nations::POR},
		{TEXT("Kim"),        TEXT("キム"),          TEXT("Minjun"),   TEXT("Seoyeon"),  &Nations::KOR},
		{TEXT("Lee"),        TEXT("イ"),            TEXT("Jiho"),     TEXT("Jiwoo"),    &Nations::KOR},
		{TEXT("Park"),       TEXT("パク"),          TEXT("Doyun"),    TEXT("Harin"),    &Nations::KOR},
		{TEXT("Patel"),      TEXT("パテル"),        TEXT("Aarav"),    TEXT("Diya"),     &Nations::IND},
		{TEXT("Kumar"),      TEXT("クマール"),      TEXT("Vihaan"),   TEXT("Ananya"),   &Nations::IND},
		{TEXT("Singh"),      TEXT("シン"),          TEXT("Arjun"),    TEXT("Priya"),    &Nations::IND},
		{TEXT("Murphy"),     TEXT("マーフィー"),    TEXT("Jack"),     TEXT("Ava"),      &Nations::IRL},
		{TEXT("Kelly"),      TEXT("ケリー"),        TEXT("Sean"),     TEXT("Aoife"),    &Nations::IRL},
		{TEXT("Byrne"),      TEXT("バーン"),        TEXT("Cillian"),  TEXT("Niamh"),    &Nations::IRL},
		// One more common surname for each nation that had three (2026-12-16): every nation now has
		// four surnames, so the per-race draw favors no nation. Appended at the end on purpose: the
		// spoken surname clips are keyed by pool index, and existing indices must not shift.
		{TEXT("Sato"),       TEXT("サトウ"),        TEXT("Haruto"),   TEXT("Mei"),      &Nations::JPN},
		{TEXT("Johansen"),   TEXT("ヨハンセン"),    TEXT("Marius"),   TEXT("Ingrid"),   &Nations::NOR},
		{TEXT("Larsson"),    TEXT("ラーション"),    TEXT("Anton"),    TEXT("Elin"),     &Nations::SWE},
		{TEXT("Christensen"),TEXT("クリステンセン"),TEXT("Frederik"), TEXT("Freja"),    &Nations::DNK},
		{TEXT("Jarvinen"),   TEXT("ヤルヴィネン"),  TEXT("Aleksi"),   TEXT("Aino"),     &Nations::FIN},
		{TEXT("Smit"),       TEXT("スミット"),      TEXT("Daan"),     TEXT("Sophie"),   &Nations::NLD},
		{TEXT("Wozniak"),    TEXT("ヴォズニャク"),  TEXT("Kacper"),   TEXT("Zofia"),    &Nations::POL},
		{TEXT("Costa"),      TEXT("コスタ"),        TEXT("Tiago"),    TEXT("Maria"),    &Nations::POR},
		{TEXT("Choi"),       TEXT("チェ"),          TEXT("Seojun"),   TEXT("Seoyeon"),  &Nations::KOR},
		{TEXT("Sharma"),     TEXT("シャルマ"),      TEXT("Kabir"),     TEXT("Diya"),    &Nations::IND},
		{TEXT("Sullivan"),   TEXT("サリヴァン"),    TEXT("Luke"),     TEXT("Ava"),      &Nations::IRL},
	};
	inline constexpr int32 PoolCount = int32(UE_ARRAY_COUNT(Pool));
	static_assert(PoolCount == 64, "16 nations x 4 surnames: no nation is favored in the draw");
	static_assert(UE_ARRAY_COUNT(Liveries) == 24, "one livery per car");

	// Teams stay fixed per car (index = car id); only the drivers rotate between races.
	inline const TCHAR* const Teams[] = {
		TEXT("Azure Kite Racing"), TEXT("Crimson Ledger Motorsport"), TEXT("Verdant Arc Racing"),
		TEXT("Ember Coast GT"), TEXT("Polar Line Racing"), TEXT("Night Comet Team"),
		TEXT("Violet Meridian GT"), TEXT("Lime Circuit Works"), TEXT("Garnet Crown Racing"),
		TEXT("Skyline Tide Racing"), TEXT("Sunvane Motorsport"), TEXT("Graphite Teal GT"),
		TEXT("Rose Static Racing"), TEXT("Deep Harbor Racing"), TEXT("Forest Pennant Racing"),
		TEXT("Silver Current GT"), TEXT("Copper Dawn Racing"), TEXT("Lagoon Spark Racing"),
		TEXT("Oxblood Works"), TEXT("Neon Fern Racing"), TEXT("Ivory Wave GT"),
		TEXT("Midnight Flare Racing"), TEXT("Gilded Hornet Racing"), TEXT("Magenta Drift Racing"),
	};
	static_assert(UE_ARRAY_COUNT(Teams) == 24, "one team per car");

	// Cars whose driver radio voice is female (1-based car numbers 3, 8, 13, 19, 23; also read by
	// FRaceAudio::LoadVoiceCast for the radio voice): those cars draw a female given name.
	inline bool DriverVoiceFemale(int32 Car)
	{
		return Car == 2 || Car == 7 || Car == 12 || Car == 18 || Car == 22;
	}

	// This race's assignment, built by SetSeed. SplitMix64 only (same stream style as the voice
	// cast): deterministic for a given race seed, independent of the sim RNG and of wall time.
	struct FAssignment
	{
		FEntry Entries[24];
		int32 PoolOf[24];
		uint64 Seed;
		bool bBuilt;
		bool bSeated; // Seat() replaced the draw by the simulator's seating
		int32 Persona[24]; // type of the person in each car, -1 none
		int32 Strong[24], Weak[24]; // abilities of the person in each car, -1 none
		bool bQualified; // qualifying set this race's grid
	};

	inline FAssignment& Assignment()
	{
		static FAssignment A{};
		return A;
	}

	inline void Build(uint64 Seed)
	{
		FAssignment& A = Assignment();
		uint64 State = Seed ^ 0x524f535445525f31ull; // "ROSTER_1"
		const auto Next = [&State]()
		{
			uint64 X = (State += 0x9e3779b97f4a7c15ull);
			X = (X ^ (X >> 30)) * 0xbf58476d1ce4e5b9ull;
			X = (X ^ (X >> 27)) * 0x94d049bb133111ebull;
			return X ^ (X >> 31);
		};
		int32 Perm[PoolCount];
		for (int32 I = 0; I < PoolCount; ++I) Perm[I] = I;
		for (int32 I = PoolCount - 1; I > 0; --I)
		{
			const int32 J = int32(Next() % uint64(I + 1));
			Swap(Perm[I], Perm[J]);
		}
		int32 At = 0;
		for (int32 Car = 0; Car < 24; ++Car)
		{
			if (DriverVoiceFemale(Car)) continue;
			const FPoolEntry& P = Pool[Perm[At++]];
			A.PoolOf[Car] = Perm[At - 1];
			A.Entries[Car] = {P.FirstM, P.Last, P.LastJa, Teams[Car], P.Nation};
		}
		for (int32 Car = 0; Car < 24; ++Car)
		{
			if (!DriverVoiceFemale(Car)) continue;
			const FPoolEntry& P = Pool[Perm[At++]];
			A.PoolOf[Car] = Perm[At - 1];
			A.Entries[Car] = {P.FirstF, P.Last, P.LastJa, Teams[Car], P.Nation};
		}
		for (int32& P : A.Persona) P = -1;
		for (int32 Car = 0; Car < 24; ++Car) A.Strong[Car] = A.Weak[Car] = -1;
		A.Seed = Seed;
		A.bBuilt = true;
		A.bSeated = false;
		A.bQualified = false;
	}

	// Called once per race with the resolved race seed (ARaceSpectatorGameMode::StartRace), before
	// anything reads the roster. A repeat call with the same seed keeps the same field.
	inline void SetSeed(uint64 Seed)
	{
		FAssignment& A = Assignment();
		if (!A.bBuilt || A.bSeated || A.Seed != Seed) Build(Seed);
	}

	// Driver personalities: the simulator seats the drawn people by their pace (sim_persona_lineup), so the names
	// follow it. Team and the woman's name stay with the car.
	inline void Seat(const int32* PoolOfCar, const int32* PersonaOfCar, int32 Cars)
	{
		FAssignment& A = Assignment();
		for (int32 Car = 0; Car < Cars && Car < 24; ++Car)
		{
			if (PoolOfCar[Car] < 0 || PoolOfCar[Car] >= PoolCount) continue;
			const FPoolEntry& P = Pool[PoolOfCar[Car]];
			A.PoolOf[Car] = PoolOfCar[Car];
			A.Entries[Car] = {DriverVoiceFemale(Car) ? P.FirstF : P.FirstM, P.Last, P.LastJa, Teams[Car], P.Nation};
			A.Persona[Car] = PersonaOfCar[Car];
		}
		A.bSeated = true;
	}

	inline void EnsureBuilt()
	{
		if (!Assignment().bBuilt) Build(0x51ab1e5eed5eed01ull);
	}

	// Pool index drawn for this car in the current race (for the spoken surname callout), or -1.
	inline int32 PoolIndexOf(int32 Car)
	{
		EnsureBuilt();
		return Car >= 0 && Car < 24 ? Assignment().PoolOf[Car] : -1;
	}

	// -SimAppNoRoster turns the names off; the broadcast then reads car numbers only, as before.
	inline bool Enabled()
	{
		static const bool bOff = FSimAppOptions::Get().bNoRoster;
		return !bOff;
	}

	inline const FEntry* Find(int32 Car)
	{
		if (!Enabled() || Car < 0 || Car >= 24) return nullptr;
		EnsureBuilt();
		return &Assignment().Entries[Car];
	}

	// The type of this car's driver as words, empty without personalities. The order is the one of TYPES in
	// crates/sim-session/src/personas.rs; a type this list does not have shows nothing.
	inline FString PersonaName(int32 Car, bool bShort)
	{
		static const bool bOff = FSimAppOptions::Get().bNoPersona;
		if (bOff || !Find(Car)) return FString();
		struct FName { const TCHAR* Short; const TCHAR* Long; };
		static const FName Names[] = {
			{TEXT("Attacker"), TEXT("Attacker")},
			{TEXT("The Wall"), TEXT("The Wall")},
			{TEXT("Metronome"), TEXT("Metronome")},
			{TEXT("Tyres"), TEXT("Tyre Whisperer")},
			{TEXT("Tactician"), TEXT("Tactician")},
			{TEXT("Wildcard"), TEXT("Wildcard")},
		};
		const int32 P = Assignment().Persona[Car];
		if (P < 0 || P >= UE_ARRAY_COUNT(Names)) return FString();
		const FName& N = Names[P];
		return bShort ? N.Short : N.Long;
	}

	// The abilities of this car's driver, as the simulation gave them (sim_ability_of).
	inline void SetAbility(int32 Car, int32 Strong, int32 Weak)
	{
		if (Car < 0 || Car >= 24) return;
		Assignment().Strong[Car] = Strong;
		Assignment().Weak[Car] = Weak;
	}

	// False without abilities, or with their display switched off.
	inline bool Abilities(int32 Car, int32& Strong, int32& Weak)
	{
		static const bool bOff = FSimAppOptions::Get().bNoAbilities;
		if (bOff || !Find(Car)) return false;
		Strong = Assignment().Strong[Car];
		Weak = Assignment().Weak[Car];
		return Strong >= 0 && Strong < 4 && Weak >= 0 && Weak < 4;
	}

	// "Strong: Rain · Weak: Starts" (short: "Rain+ Starts-"), empty without abilities. The order of the names is
	// that of sim_session::ability_of.
	inline FString AbilityLine(int32 Car, bool bJapanese, bool bShort)
	{
		int32 S = -1, W = -1;
		if (!Abilities(Car, S, W)) return FString();
		static const TCHAR* English[] = {TEXT("Rain"), TEXT("Qualifying"), TEXT("Starts"), TEXT("Tyres")};
		static const TCHAR* Japanese[] = {TEXT("雨"), TEXT("予選"), TEXT("スタート"), TEXT("タイヤ")};
		const TCHAR* const* Names = bJapanese ? Japanese : English;
		if (bShort)
		{
			return bJapanese ? FString::Printf(TEXT("%s◎ %s△"), Names[S], Names[W]) : FString::Printf(TEXT("%s+ %s-"), Names[S], Names[W]);
		}
		return bJapanese ? FString::Printf(TEXT("得意 %s · 苦手 %s"), Names[S], Names[W])
			: FString::Printf(TEXT("Strong: %s · Weak: %s"), Names[S], Names[W]);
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
	// Team: the name to say instead of the roster's own (a real Formula team).
	inline FString Introduce(int32 Car, const TCHAR* Team = nullptr, bool bJapanese = false)
	{
		const FEntry* E = Find(Car);
		if (!E) return FString::Printf(TEXT("#%d"), Car + 1);
		const FString Type = PersonaName(Car, false);
		const FString Ability = AbilityLine(Car, bJapanese, true);
		return FString::Printf(TEXT("#%d   %c. %s   %s   /   %s%s%s%s%s"), Car + 1, E->First[0],
			*FString(E->Last).ToUpper(), E->Nation->Code, Team ? Team : E->Team, Type.IsEmpty() ? TEXT("") : TEXT("   /   "), *Type,
			Ability.IsEmpty() ? TEXT("") : TEXT("   "), *Ability);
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
