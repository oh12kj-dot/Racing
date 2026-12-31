// The commentary speaks of abilities only for what the record shows (ue/Source/RaceSpectator/RaceAbilityTalk.h).
#include "RaceAbilityTalk.h"
#include <cstdio>

using namespace RaceAbilityTalk;

static int Failed = 0;
#define CHECK(x) do { if (!(x)) { std::printf("FAIL line %d: %s\n", __LINE__, #x); ++Failed; } } while (0)

int main()
{
	FSaid S;
	// Rain: only in the wet, only for a driver whose strong or weak point it is, at most two lines.
	CHECK(RainLine(S, false, 0, Rain, Starts) == ELine::None);
	CHECK(RainLine(S, true, 0, Tyres, Starts) == ELine::None);
	CHECK(RainLine(S, true, -1, Rain, Starts) == ELine::None);
	CHECK(RainLine(S, true, 0, Rain, Starts) == ELine::RainStrong);
	Take(S, ELine::RainStrong, 0);
	CHECK(RainLine(S, true, 0, Rain, Starts) == ELine::None); // the same car
	CHECK(RainLine(S, true, 1, Tyres, Rain) == ELine::RainWeak);
	Take(S, ELine::RainWeak, 1);
	CHECK(RainLine(S, true, 2, Rain, Starts) == ELine::None);

	// Qualifying: only when it was run, only the first three.
	CHECK(QualifyingLine(S, false, 2, Qualifying, 1) == ELine::None);
	CHECK(QualifyingLine(S, true, 2, Qualifying, 4) == ELine::None);
	CHECK(QualifyingLine(S, true, 2, Rain, 1) == ELine::None);
	CHECK(QualifyingLine(S, true, 2, Qualifying, 1) == ELine::Pole);
	CHECK(QualifyingLine(S, true, 2, Qualifying, 3) == ELine::FrontThree);

	// Starts: two places or more, the right way for the driver.
	CHECK(StartLine(S, 3, Starts, Rain, 8, 7) == ELine::None);
	CHECK(StartLine(S, 3, Starts, Rain, 8, 11) == ELine::None);
	CHECK(StartLine(S, 3, Starts, Rain, 8, 6) == ELine::StartStrong);
	CHECK(StartLine(S, 3, Rain, Starts, 8, 10) == ELine::StartWeak);
	CHECK(StartLine(S, 3, Rain, Starts, 0, 10) == ELine::None); // no grid place recorded
	Take(S, ELine::StartStrong, 3);
	CHECK(StartLine(S, 4, Starts, Rain, 8, 2) == ELine::None); // one start line a race

	// Four lines in all.
	Take(S, ELine::Pole, 2);
	CHECK(S.Lines == 4);
	int Laps[4] = {9, 4, 3, -1}, Compound[4] = {1, 1, 1, 1};
	CHECK(StintLine(S, 0, Tyres, Laps, Compound, 4) == ELine::None);

	// Stint: the longest on that compound, with others who have gone less far.
	FSaid T;
	CHECK(StintLine(T, 0, Tyres, Laps, Compound, 4) == ELine::Stint);
	CHECK(StintLine(T, 0, Rain, Laps, Compound, 4) == ELine::None);
	CHECK(StintLine(T, 1, Tyres, Laps, Compound, 4) == ELine::None); // car 0 has gone further
	int Level[3] = {9, 9, 9};
	CHECK(StintLine(T, 0, Tyres, Level, Compound, 3) == ELine::None); // nobody stopped
	int Other[3] = {5, 9, 4}, Mixed[3] = {4, 1, 1};
	CHECK(StintLine(T, 0, Tyres, Other, Mixed, 3) == ELine::Stint); // the longer run is on another compound
	int Tied[4] = {9, 9, 3, 3};
	CHECK(StintLine(T, 0, Tyres, Tied, Compound, 4) == ELine::None); // another has gone just as far
	Take(T, ELine::Stint, 0);
	CHECK(StintLine(T, 2, Tyres, Other, Mixed, 3) == ELine::None);

	if (Failed) { std::printf("%d failed\n", Failed); return 1; }
	std::printf("PASS ability talk\n");
	return 0;
}
