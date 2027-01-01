// The rows of the race setup screen, in the order of the screen. To add a choice, add a member to FRaceSetup (with its
// key in ToJson/FromJson) and a row here. What can be chosen together is decided by the simulation (sim_race_setup_check).
//   RACE_ROW_GROUP(Id, Name)
//   RACE_ROW_CHOICE(Member, Group, Name, Values)     Values: "first|second|..." for 0, 1, ...
//   RACE_ROW_STEPPER(Member, Group, Name, Min, Max)
//   RACE_ROW_COUNTS(Member, Group, Name)             cars of every model, shown while Member is ByModel
//   RACE_ROW_TOGGLE(Member, Group, Name)
//   RACE_ROW_FEATURE(Member, Group, Name, IsPersonality)  saved optional feature; launch default if absent
//   RACE_ROW_SERIES_ACTION(Member, Group, Name)
//   RACE_ROW_TEXT(Member, Group, Name)               the seed: random, or a number
#ifndef RACE_ROW_GROUP
#define RACE_ROW_GROUP(Id, Name)
#endif
#ifndef RACE_ROW_CHOICE
#define RACE_ROW_CHOICE(Member, Group, Name, Values)
#endif
#ifndef RACE_ROW_STEPPER
#define RACE_ROW_STEPPER(Member, Group, Name, Min, Max)
#endif
#ifndef RACE_ROW_COUNTS
#define RACE_ROW_COUNTS(Member, Group, Name)
#endif
#ifndef RACE_ROW_TOGGLE
#define RACE_ROW_TOGGLE(Member, Group, Name)
#endif
#ifndef RACE_ROW_FEATURE
#define RACE_ROW_FEATURE(Member, Group, Name, Persona)
#endif
#ifndef RACE_ROW_SERIES_ACTION
#define RACE_ROW_SERIES_ACTION(Member, Group, Name)
#endif
#ifndef RACE_ROW_TEXT
#define RACE_ROW_TEXT(Member, Group, Name)
#endif

RACE_ROW_GROUP(Cars, "CARS")
RACE_ROW_CHOICE(Class, Cars, "Class", "GT3|F1|Road Sport|Mixed")
RACE_ROW_CHOICE(Mix, Cars, "Classes", "GT3 + Road Sport|F1 + GT3|F1 + Road Sport|All three") // Mixed only
RACE_ROW_STEPPER(Cars, Cars, "Cars on the grid", 1, FRaceSetup::MostCars)
RACE_ROW_CHOICE(LineUp, Cars, "Line-up", "Auto|Three models|By model")
RACE_ROW_COUNTS(LineUp, Cars, "")
RACE_ROW_CHOICE(Order, Cars, "Starting order", "Usual|Shuffled")
RACE_ROW_CHOICE(MixedGrid, Cars, "Mixed grid", "Qualifying order|Slow class first")
RACE_ROW_GROUP(Race, "RACE")
RACE_ROW_CHOICE(Track, Race, "Circuit", "Aoyama Ring|Hayakaze Speedway|Tsuzura Park|Akarimachi Street|Yamabiko Ridge")
RACE_ROW_STEPPER(Laps, Race, "Laps", FRaceSetup::FewestLaps, FRaceSetup::MostLaps)
RACE_ROW_CHOICE(Pit, Race, "Pit stops", "Default|None|Optional|1 stop")
RACE_ROW_TOGGLE(Qualifying, Race, "Qualifying")
RACE_ROW_GROUP(Conditions, "CONDITIONS")
RACE_ROW_CHOICE(Weather, Conditions, "Weather", "Clear|Light rain")
RACE_ROW_CHOICE(Time, Conditions, "Time of day", "Usual|09:00|13:00|17:00|19:30")
RACE_ROW_GROUP(Rules, "RULES")
RACE_ROW_TOGGLE(Damage, Rules, "Contact damage")
RACE_ROW_FEATURE(DriverPersonality, Rules, "Driver Personality", 1)
RACE_ROW_TOGGLE(Abilities, Rules, "Driver Abilities")
RACE_ROW_FEATURE(Penalties, Rules, "Penalties", 0)
RACE_ROW_TOGGLE(Strategy, Rules, "Race Strategy")
RACE_ROW_GROUP(Other, "OTHER")
RACE_ROW_TEXT(Seed, Other, "Seed")
RACE_ROW_CHOICE(Series, Other, "Race mode", "Single race|Series")
RACE_ROW_SERIES_ACTION(NewSeries, Other, "Series results")

#undef RACE_ROW_GROUP
#undef RACE_ROW_CHOICE
#undef RACE_ROW_STEPPER
#undef RACE_ROW_COUNTS
#undef RACE_ROW_TOGGLE
#undef RACE_ROW_FEATURE
#undef RACE_ROW_SERIES_ACTION
#undef RACE_ROW_TEXT
