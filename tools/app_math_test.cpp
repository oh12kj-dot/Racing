// Builds and checks the app's plain calculations without the engine:
//   g++ -std=c++17 -I ue/Source/RaceSpectator tools/app_math_test.cpp
//   cl /std:c++17 /EHsc /W4 /WX /I ue\Source\RaceSpectator tools\app_math_test.cpp
// The expected numbers were printed by the code as it was before the calculations moved into these headers
// (commit a46ed8dc), for the same made-up race.
#include "RaceGridShots.h"
#include "RaceIncidentRules.h"
#include "RaceOrder.h"
#include "RaceSectors.h"
#include <cstdio>
#include <string>

namespace
{
	int Failures = 0;
#define EXPECT(c) do { if (!(c)) { std::printf("FAIL %s:%d %s\n", __FILE__, __LINE__, #c); ++Failures; } } while (0)

	constexpr double Hz = 60.;

	void Same(const char* What, const std::string& Got, const std::string& Want)
	{
		if (Got != Want) { std::printf("FAIL %s\n  got  %s\n  want %s\n", What, Got.c_str(), Want.c_str()); ++Failures; }
	}
	template <typename... A> std::string Text(const char* Format, A... Args)
	{
		char Out[128]; std::snprintf(Out, sizeof Out, Format, Args...); return Out;
	}

	// --- the made-up race -------------------------------------------------------------------------------------
	struct FCarNow { double S = 0.; uint32_t Laps = 0; double T = 0., Yaw = 0., Speed = 0.; bool bRunning = true, bRacing = true; };

	/** Two circuits: one with the line at 0, one with the line at 1000 m and a split just before it. */
	struct FCircuit { double Lap, Line; std::vector<double> Splits; };
	const FCircuit& Circuit(int I)
	{
		static const FCircuit All[] = {{4139.087, 0., {.31, .655}}, {3000., 4000., {.2, .333, .9}}};
		return All[I];
	}

	/** Car C after Frame frames: it starts 8 m behind the car before, on a track Lap metres round, never two alike. */
	struct FDrive
	{
		int Track, Car;
		double S, Before;
		uint32_t Laps = 0;
		FDrive(int InTrack, int C) : Track(InTrack), Car(C)
		{
			S = Before = std::fmod(Circuit(Track).Line, Circuit(Track).Lap) - 12. - 8. * C;
			if (S < 0.) { S += Circuit(Track).Lap; }
		}
		FCarNow Step(int64_t Frame)
		{
			const double Time = static_cast<double>(Frame) / Hz, Lap = Circuit(Track).Lap, Line = std::fmod(Circuit(Track).Line, Lap);
			FCarNow Out;
			Out.Speed = std::fmin(Time * 9., 55. + 8. * std::sin(Time * .11) - .6 * Car);
			// The third car: spins at 130 s, off the road at 190 s, then slow (one incident), stops running for a while at 230 s.
			if (Car == 2)
			{
				if (Time > 130. && Time < 131.) { Out.T = -9.5; Out.Yaw = 1.2; }
				if (Time > 190. && Time < 192.) { Out.T = 9.; }
				if (Time > 194. && Time < 197.) { Out.Speed *= .5; }
				if (Time > 230. && Time < 235.) { Out.bRunning = false; }
			}
			// The fifth: off three times, the first two within ten seconds, and slow on its own.
			if (Car == 4)
			{
				if ((Time > 170. && Time < 171.) || (Time > 176. && Time < 177.) || (Time > 190. && Time < 191.)) { Out.T = 9.; }
				if (Time > 210. && Time < 213.) { Out.Speed *= .5; }
			}
			if (Car == 1 && Time > 120. && Time < 140.) { Out.T = 14.; Out.Speed = 20.; Out.bRacing = false; }
			S += Out.Speed / Hz;
			if (S >= Lap) { S -= Lap; }
			// Laps count at the line.
			const double A = std::fmod(Before - Line + Lap, Lap), B = std::fmod(S - Line + Lap, Lap);
			if (B < A - Lap / 2.) { ++Laps; }
			Before = S;
			// The order wants metres past the line.
			Out.S = S; Out.Laps = Laps;
			return Out;
		}
	};
	constexpr double RoadWidth = 6.;
	constexpr int NumCars = 20;
	constexpr int64_t NumFrames = 15000;
}

#ifndef APP_MATH_INPUTS_ONLY
int main()
{
	for (int Track = 0; Track < 2; ++Track)
	{
		const FCircuit& C = Circuit(Track);
		const RaceSectors::FBounds Bounds = RaceSectors::Find(C.Splits.data(), static_cast<int32_t>(C.Splits.size()), C.Lap, C.Line);
		std::string Got = Text("line %d", Bounds.Line);
		for (const double At : Bounds.At) { Got += Text(" %.6f", At); }
		Got += " |";
		RaceSectors::FClock Clock;
		FDrive Car(Track, 2);
		for (int64_t F = 0; F < NumFrames; ++F)
		{
			const FCarNow Now = Car.Step(F);
			Clock.Step(Bounds, Now.S, Now.bRunning, F, Hz, [&](int32_t Sector, double Seconds)
			{
				Got += Text(" %lld:%d:%.4f", static_cast<long long>(F), Sector, Seconds);
			});
		}
		static const char* const Want[] = {
			"line 0 0.000000 1283.116970 2711.101985 | 1504:0:22.5667 3248:1:29.0667 4707:2:24.3167 6228:0:25.3500 7778:1:25.8333 9372:2:26.5667 10852:0:24.6667 12444:1:26.5333",
			"line 2 600.000000 999.000000 1000.000000 2700.000000 | 1972:2:30.3667 3116:3:19.0667 3571:0:7.5833 5312:2:29.0000 6453:3:19.0167 6919:0:7.7667 8655:2:28.9167 9789:3:18.9000 10265:0:7.9333 12097:2:30.5167 13233:3:18.9333 13707:0:7.9000"};
		Same("sectors", Got, Want[Track]);
	}
	EXPECT(RaceSectors::Find(nullptr, 0, 4000., 0.).Num() == 0); // no splits: no sectors
	{
		const double Splits[] = {0., .5}; // a split on the line counts once
		const RaceSectors::FBounds B = RaceSectors::Find(Splits, 2, 4000., 0.);
		EXPECT(B.Num() == 2 && B.Line == 0);
	}

	// How far the third car is behind the first, by when the first was at the same place.
	{
		std::vector<RaceOrder::FPlace> First, Third;
		std::vector<double> Speed;
		FDrive A(0, 0), B(0, 2);
		for (int64_t F = 0; F < NumFrames; ++F)
		{
			const FCarNow X = A.Step(F), Y = B.Step(F);
			First.push_back({X.Laps, X.S}); Third.push_back({Y.Laps, Y.S}); Speed.push_back(Y.Speed);
		}
		std::string Got;
		for (const int64_t F : {int64_t(0), int64_t(30), int64_t(200), int64_t(900), int64_t(6500), int64_t(12000), NumFrames - 1})
		{
			const RaceOrder::FPlace Now = Third[size_t(F)];
			const auto Reached = [&](int64_t I) { return RaceOrder::AtOrPast(First[size_t(I)], Now); };
			double Gap = NAN;
			if (Reached(F))
			{
				Gap = Reached(0) ? RaceOrder::Metres(First[size_t(F)], Now, Circuit(0).Lap) / std::fmax(Speed[size_t(F)], 5.)
					: static_cast<double>(F - RaceOrder::FirstFrame(0, F, Reached)) / Hz;
			}
			Got += Text("%.6f ", Gap);
		}
		Same("gaps", Got, "3.200000 3.200000 0.566667 0.400000 2.800000 5.800000 6.333333 ");
	}
	EXPECT(RaceOrder::LapsDown({5, 100.}, {4, 200.}) == 0); // most of a lap, but not a whole one
	EXPECT(RaceOrder::LapsDown({5, 200.}, {4, 100.}) == 1);
	EXPECT(RaceOrder::ShortWay(3990., 4000.) == -10. && RaceOrder::ShortWay(-3990., 4000.) == 10. && RaceOrder::ShortWay(1500., 4000.) == 1500.);
	EXPECT(RaceOrder::FinishedBefore(5, 900, 4, 800) && RaceOrder::FinishedBefore(5, 800, 5, 900) && !RaceOrder::FinishedBefore(5, 900, 5, 900));

	// Incidents of the made-up race, joined as the app joins them.
	{
		using namespace RaceIncidentRules;
		struct FIncident { double Start, End; int Car; int Kind; bool bMinor; };
		std::vector<FIncident> All;
		std::vector<FDrive> Cars;
		for (int C = 0; C < NumCars; ++C) { Cars.emplace_back(0, C); }
		const double Lap = Circuit(0).Lap;
		std::vector<FPace> Paces(static_cast<size_t>(std::ceil(Lap / 10.)));
		FCarWatch Watch[NumCars];
		int Last[NumCars], Place[NumCars];
		bool bOpen[NumCars] = {}, bRan[NumCars];
		for (int C = 0; C < NumCars; ++C) { Last[C] = Place[C] = -1; bRan[C] = true; }
		double Green = -1.;
		for (int64_t F = 0; F < NumFrames; ++F)
		{
			const double T = static_cast<double>(F) / Hz;
			FCarNow Now[NumCars];
			for (int C = 0; C < NumCars; ++C) { Now[C] = Cars[size_t(C)].Step(F); }
			for (int C = 0; C < NumCars && Green < 0.; ++C) { if (Now[C].Speed > 1.) { Green = T; } }
			if (Green < 0.) { continue; }
			for (int C = 0; C < NumCars; ++C)
			{
				const FCarNow& N = Now[C];
				if (!N.bRunning)
				{
					if (bRan[C]) { All.push_back({T, T + 8., C, Retired, false}); }
					bRan[C] = bOpen[C] = false;
					continue;
				}
				bRan[C] = true;
				const int At = PlaceAt(N.S, Lap, 10., static_cast<int32_t>(Paces.size()));
				if (N.bRacing && At != Place[C]) { Paces[size_t(At)].Add(N.Speed); }
				Place[C] = At;
				const FSigns Signs = Watch[C].Look({N.T, RoadWidth, N.Yaw, N.Speed, N.bRacing, T >= Green + 20.}, Paces[size_t(At)], int32_t(Hz));
				if (Signs.Any() && !bOpen[C])
				{
					if (Last[C] >= 0 && Continues(uint8_t(All[size_t(Last[C])].Kind), All[size_t(Last[C])].End, T))
					{
						FIncident& I = All[size_t(Last[C])];
						I.End = T;
						if (!Signs.IsMinor() && I.bMinor) { I.bMinor = false; I.Kind = Signs.Kind(); }
					}
					else
					{
						Last[C] = int(All.size());
						All.push_back({BeganAt(Signs.Kind(), T), T, C, Signs.Kind(), Signs.IsMinor()});
					}
				}
				if (Signs.Any() && Last[C] >= 0) { All[size_t(Last[C])].End = T; }
				bOpen[C] = Signs.Any();
			}
		}
		std::string Got;
		for (const FIncident& I : All) { Got += Text("%.4f-%.4f car %d kind %d%s; ", I.Start, I.End, I.Car, I.Kind, I.bMinor ? " minor" : ""); }
		Same("incidents", Got, "130.0167-130.9833 car 2 kind 1; 170.0000-176.9833 car 4 kind 0 minor; 190.0000-191.9833 car 2 kind 0 minor; 190.0000-190.9833 car 4 kind 0 minor; 210.0000-212.9833 car 4 kind 2; 230.0167-238.0167 car 2 kind 3; ");
	}

	{
		RaceIncidentRules::FPace Pace;
		for (int I = 1; I < RaceIncidentRules::FPace::Enough; ++I) { EXPECT(!Pace.Add(50.) && !Pace.IsKnown()); }
		EXPECT(Pace.Add(50.) && Pace.IsKnown());                    // the 24th car makes it known
		for (int I = 0; I < 64; ++I) { Pace.Add(0.); }
		EXPECT(!Pace.IsKnown());                                    // a place where everyone stands has no pace
	}

	// Pictures before the start: 6, 5, 5.5, 4 and 2.5 s.
	{
		const double Seconds[] = {6., 5., 5.5, 4., 2.5};
		const auto Of = [&](int32_t I) { return Seconds[I]; };
		std::string Got;
		for (const double In : {0., 5.99, 6., 16.4, 16.5, 20.4, 20.5, 30.})
		{
			const RaceGridShots::FNow Now = RaceGridShots::At(In, 5, Of);
			Got += Text("%d:%.4f ", Now.Shot, Now.In);
		}
		Same("grid pictures", Got, "0:0.0000 0:5.9900 1:0.0000 2:5.4000 3:0.0000 3:3.9000 4:0.0000 4:9.5000 ");
	}
	std::printf(Failures ? "%d failed\n" : "app math: all passed\n", Failures);
	return Failures != 0;
}
#endif
