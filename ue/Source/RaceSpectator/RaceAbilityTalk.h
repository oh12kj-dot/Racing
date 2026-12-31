#pragma once

// When the commentary may speak of a driver's abilities: only for what the race record shows, at most four lines a race
// and never twice about the same car. No engine types, so tools/commentary_tests can compile it alone.
namespace RaceAbilityTalk
{
	// The numbers of sim_session::ability_of.
	enum EAbility { Rain = 0, Qualifying = 1, Starts = 2, Tyres = 3 };
	constexpr int MaxLines = 4, MaxRainLines = 2;

	enum class ELine { None, RainStrong, RainWeak, StartStrong, StartWeak, Pole, FrontThree, Stint };

	struct FSaid
	{
		int Lines = 0, RainLines = 0;
		bool bStart = false, bQualifying = false, bStint = false;
		unsigned Cars = 0; // bit per car already spoken of
	};

	inline bool MaySpeakOf(const FSaid& Said, int Car)
	{
		return Car >= 0 && Car < 32 && Said.Lines < MaxLines && !(Said.Cars & (1u << Car));
	}

	// A wet race, a car in the picture.
	inline ELine RainLine(const FSaid& Said, bool bWet, int Car, int Strong, int Weak)
	{
		if (!bWet || !MaySpeakOf(Said, Car) || Said.RainLines >= MaxRainLines) return ELine::None;
		return Strong == Rain ? ELine::RainStrong : Weak == Rain ? ELine::RainWeak : ELine::None;
	}

	// The grid was set by qualifying, and the driver who is good at it is in the first three.
	inline ELine QualifyingLine(const FSaid& Said, bool bQualified, int Car, int Strong, int Position)
	{
		if (!bQualified || !MaySpeakOf(Said, Car) || Said.bQualifying || Strong != Qualifying || Position < 1 || Position > 3) return ELine::None;
		return Position == 1 ? ELine::Pole : ELine::FrontThree;
	}

	// Past the first corner: a good starter two places up or more, a poor one two down or more.
	inline ELine StartLine(const FSaid& Said, int Car, int Strong, int Weak, int Grid, int Position)
	{
		if (!MaySpeakOf(Said, Car) || Said.bStart || Grid < 1 || Position < 1) return ELine::None;
		if (Strong == Starts && Grid - Position >= 2) return ELine::StartStrong;
		if (Weak == Starts && Position - Grid >= 2) return ELine::StartWeak;
		return ELine::None;
	}

	// The longest run on the tyres it is on: everyone else on that compound has gone less far, and so has at least half
	// of the whole field (in a race nobody has stopped in, everyone has gone the same and there is nothing to say).
	// Laps[I] < 0: that car is out of the race (a car in the pit lane still counts).
	inline ELine StintLine(const FSaid& Said, int Car, int Strong, const int* Laps, const int* Compound, int Count)
	{
		if (!MaySpeakOf(Said, Car) || Said.bStint || Strong != Tyres || Car >= Count || Laps[Car] < 3) return ELine::None;
		int Others = 0, Shorter = 0;
		for (int I = 0; I < Count; ++I)
		{
			if (I == Car || Laps[I] < 0) continue;
			if (Compound[I] == Compound[Car] && Laps[I] >= Laps[Car]) return ELine::None;
			++Others;
			Shorter += Laps[I] < Laps[Car];
		}
		return Others > 0 && Shorter * 2 >= Others ? ELine::Stint : ELine::None;
	}

	inline void Take(FSaid& Said, ELine Line, int Car)
	{
		if (Line == ELine::None) return;
		++Said.Lines;
		Said.Cars |= 1u << Car;
		if (Line == ELine::RainStrong || Line == ELine::RainWeak) ++Said.RainLines;
		else if (Line == ELine::StartStrong || Line == ELine::StartWeak) Said.bStart = true;
		else if (Line == ELine::Pole || Line == ELine::FrontThree) Said.bQualifying = true;
		else Said.bStint = true;
	}
}
