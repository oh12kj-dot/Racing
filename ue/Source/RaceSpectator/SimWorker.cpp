#include "SimWorker.h"

#include "HAL/PlatformTime.h"
#include "HAL/RunnableThread.h"

FSimWorker::FSimWorker(FSimRaceInputs InInputs, FSimRecording& InRecording)
	: Inputs(MoveTemp(InInputs))
	, Recording(InRecording)
{
}

FSimWorker::~FSimWorker()
{
	StopAndJoin();
}

bool FSimWorker::Start()
{
	Thread = FRunnableThread::Create(this, TEXT("SimWorker"), 0, TPri_Normal);
	return Thread != nullptr;
}

void FSimWorker::StopAndJoin()
{
	if (Thread)
	{
		Stop();
		Thread->WaitForCompletion();
		delete Thread;
		Thread = nullptr;
	}
}

FString FSimWorker::GetError() const
{
	return Error;
}

void FSimWorker::SetError(const FString& What, int32 Code)
{
	// sim_last_error is thread-local: read it here, on the thread that made the failing call.
	const char* Raw = sim_last_error();
	Error = FString::Printf(TEXT("%s code=%d last_error=%s"), *What, Code, Raw ? UTF8_TO_TCHAR(Raw) : TEXT(""));
	bFailed.store(true, std::memory_order_release);
}

bool FSimWorker::RecordFrame(SimRace* Race)
{
	FSimFrame* F = Recording.BeginAppend();
	if (!F)
	{
		return false; // recording full: normal end
	}
	SimRaceClock Clock{};
	int32 Rc = sim_race_clock(Race, &Clock);
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_clock"), Rc); return false; }
	F->SimTick = Clock.sim_tick;

	uint32 Written = 0;
	Rc = sim_race_body_poses(Race, F->Body, SimMaxCars, &Written);
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_body_poses"), Rc); return false; }
	F->CarCount = Written;
	Rc = sim_race_wheel_poses(Race, F->Wheel, SimMaxCars * 4, &Written);
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_wheel_poses"), Rc); return false; }
	Rc = sim_race_car_status(Race, F->Status, SimMaxCars, &Written);
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_car_status"), Rc); return false; }
	Rc = sim_race_classification(Race, F->Classification, SimMaxCars, &Written);
	if (Rc != SIM_OK) { SetError(TEXT("sim_race_classification"), Rc); return false; }
	F->ClassCount = Written;

	Recording.Publish();
	return true;
}

uint32 FSimWorker::Run()
{
	Abi = sim_ffi_abi_version();
	SimRace* Race = nullptr;
	const int32 Rc = sim_race_create(Inputs.TrackJson.c_str(), Inputs.SpecJson.c_str(), Inputs.PitJson.c_str(),
		Inputs.Seed, Inputs.Arm, &Race);
	if (Rc != SIM_OK)
	{
		SetError(TEXT("sim_race_create"), Rc);
		return 1;
	}
	if (sim_race_vehicle_count(Race) > static_cast<uint32>(SimMaxCars))
	{
		Error = FString::Printf(TEXT("vehicle_count %u > %d"), sim_race_vehicle_count(Race), SimMaxCars);
		bFailed.store(true, std::memory_order_release);
		sim_race_destroy(Race);
		return 1;
	}

	const double T0 = FPlatformTime::Seconds();
	bool bOk = RecordFrame(Race); // frame 0: state right after creation
	while (bOk && !bStopRequested.load(std::memory_order_acquire))
	{
		const int32 StepRc = sim_race_step(Race, 1);
		if (StepRc != SIM_OK)
		{
			SetError(TEXT("sim_race_step"), StepRc);
			break;
		}
		bOk = RecordFrame(Race);
	}
	ComputeSeconds = FPlatformTime::Seconds() - T0;

	sim_race_destroy(Race);
	bFinished.store(true, std::memory_order_release);
	return HasFailed() ? 1 : 0;
}
