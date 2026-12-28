#include "SimRecording.h"

FSimRecording::FSimRecording(int64 InMaxFrames)
	: Capacity(FMath::Max<int64>(1, InMaxFrames))
{
	const int64 NumChunks = (Capacity + FramesPerChunk - 1) / FramesPerChunk;
	Chunks.SetNumZeroed(static_cast<int32>(NumChunks));
}

FSimRecording::~FSimRecording()
{
    if(ExtendedFrames){ExtendedFrames->~ChunkStore();std::free(ExtendedFrames);}
    if(PenaltyState){PenaltyState->~Timeline();std::free(PenaltyState);}
    if(PenaltyCursors){PenaltyCursors->~ChunkStore();std::free(PenaltyCursors);}
	for (FSimFrame* Chunk : Chunks)
	{
		if (Chunk)
		{
			FMemory::Free(Chunk);
		}
	}
}

FSimFrame* FSimRecording::BeginAppend()
{
    if(bPenaltyEnabled.load(std::memory_order_acquire)){
        if(!bPenaltyReserved || PendingPenaltyFrame || PenaltyRecordingFailed())return nullptr;
        PendingPenaltyFrame=ExtendedFrames->BeginReserved();return PendingPenaltyFrame;
    }
	if (Written >= Capacity)
	{
		return nullptr;
	}
	const int32 ChunkIndex = static_cast<int32>(Written / FramesPerChunk);
	if (!Chunks[ChunkIndex])
	{
		void* Mem = FMemory::Malloc(sizeof(FSimFrame) * FramesPerChunk, alignof(FSimFrame));
		FMemory::Memzero(Mem, sizeof(FSimFrame) * FramesPerChunk);
		Chunks[ChunkIndex] = static_cast<FSimFrame*>(Mem);
	}
	return &Chunks[ChunkIndex][Written % FramesPerChunk];
}

bool FSimRecording::Publish()
{
    if(bPenaltyEnabled.load(std::memory_order_acquire)){
        if(!PendingPenaltyFrame||!PendingCursor.Enabled||PenaltyRecordingFailed()||PenaltyState->Failed())return false;
        if(!PenaltyCursors->PushReserved(PendingCursor)||!ExtendedFrames->CommitReserved()){bPenaltyFailed.store(true,std::memory_order_release);return false;}
        PenaltyState->Publish();PenaltyCursors->Publish();ExtendedFrames->Publish();
        PendingPenaltyFrame=nullptr;PendingCursor={};bPenaltyReserved=false;
    }
    ++Written;
    Published.store(Written,std::memory_order_release);return true;
}

const FSimFrame& FSimRecording::Get(int64 Index) const
{
	check(Index >= 0 && Index < NumPublished());
    if(bPenaltyEnabled.load(std::memory_order_acquire)){const auto* F=ExtendedFrames->Read(static_cast<size_t>(Index));check(F);return *F;}
	return Chunks[static_cast<int32>(Index / FramesPerChunk)][Index % FramesPerChunk];
}


bool FSimRecording::EnablePenaltyRecording(uint32 Cars)
{
    if(Written!=0||bPenaltyEnabled.load(std::memory_order_acquire)||!Cars||Cars>SimMaxCars)return false;
    using Store=RacePenalty::ChunkStore<FSimFrame,FramesPerChunk>;
    using Cursors=RacePenalty::ChunkStore<RacePenalty::Cursor,FramesPerChunk>;
    void* Frames=std::malloc(sizeof(Store));void* Timeline=std::malloc(sizeof(RacePenalty::Timeline));void* CursorMemory=std::malloc(sizeof(Cursors));
    if(!Frames||!Timeline||!CursorMemory){std::free(Frames);std::free(Timeline);std::free(CursorMemory);return false;}
    ExtendedFrames=new(Frames) Store();PenaltyState=new(Timeline) RacePenalty::Timeline(Cars);PenaltyCursors=new(CursorMemory) Cursors();
    bPenaltyEnabled.store(true,std::memory_order_release);return true;
}

bool FSimRecording::ReservePenaltyFrame(RacePenalty::Reservation Bound)
{
    if(!bPenaltyEnabled.load(std::memory_order_acquire)||bPenaltyReserved||PenaltyRecordingFailed())return false;
    if(!ExtendedFrames->Reserve(1)||!PenaltyCursors->Reserve(1)||!PenaltyState->ReserveTick(Bound))return false;
    ExtendedCapacity.store(static_cast<int64>(ExtendedFrames->Capacity()),std::memory_order_release);
    bPenaltyReserved=true;return true;
}

void FSimRecording::CancelPenaltyFrame()
{
    if(bPenaltyReserved&&PenaltyState){PenaltyState->CancelReservation();bPenaltyReserved=false;PendingPenaltyFrame=nullptr;PendingCursor={};}
}

bool FSimRecording::RecordPenaltyFrame(FSimFrame& Frame,const SimIncidentView* Views,size_t NumViews,const SimPenaltyEvent* Penalties,size_t NumPenalties,const SimPenaltyStatus& Status,const SimOfficialRow* Official,size_t NumOfficial)
{
    if(!bPenaltyReserved||PendingPenaltyFrame!=&Frame||!PenaltyState||!PenaltyState->Record(Frame.SimTick,Views,NumViews,Penalties,NumPenalties,Status,Official,NumOfficial,PendingCursor)){
        bPenaltyFailed.store(true,std::memory_order_release);return false;
    }
    return true;
}

const RacePenalty::Cursor* FSimRecording::GetPenaltyCursor(int64 Index) const
{
    if(Index<0||Index>=NumPublished()||!bPenaltyEnabled.load(std::memory_order_acquire))return nullptr;
    return PenaltyCursors->Read(static_cast<size_t>(Index));
}
