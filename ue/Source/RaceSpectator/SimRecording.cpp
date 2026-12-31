#include "SimRecording.h"

FSimRecording::FSimRecording(int64 InMaxFrames)
	: Capacity(FMath::Max<int64>(1, InMaxFrames))
{
	const int64 NumChunks = (Capacity + FramesPerChunk - 1) / FramesPerChunk;
	Chunks.SetNumZeroed(static_cast<int32>(NumChunks));
}

FSimRecording::~FSimRecording()
{
    if(StrategyFrames){StrategyFrames->~ChunkStore();std::free(StrategyFrames);}
    if(StrategyEvents){StrategyEvents->~ChunkStore();std::free(StrategyEvents);}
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
    const bool bStrategy=bStrategyEnabled.load(std::memory_order_acquire);
    if(bStrategy && StrategyFrames->SizeWritten()!=size_t(Written+1)) return false;
    if(bPenaltyEnabled.load(std::memory_order_acquire)){
        if(!PendingPenaltyFrame||!PendingCursor.Enabled||PenaltyRecordingFailed()||PenaltyState->Failed())return false;
        if(!PenaltyCursors->PushReserved(PendingCursor)||!ExtendedFrames->CommitReserved()){bPenaltyFailed.store(true,std::memory_order_release);return false;}
        PenaltyState->Publish();PenaltyCursors->Publish();ExtendedFrames->Publish();
        PendingPenaltyFrame=nullptr;PendingCursor={};bPenaltyReserved=false;
    }
    if(bStrategy){StrategyEvents->Publish();StrategyFrames->Publish();}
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


bool FSimRecording::EnableStrategyRecording()
{
    if(Written!=0||bStrategyEnabled.load(std::memory_order_acquire))return false;
    using Frames=RacePenalty::ChunkStore<FSimStrategyFrame,FramesPerChunk>;
    using Events=RacePenalty::ChunkStore<SimStrategyEvent>;
    void* FM=std::malloc(sizeof(Frames));void* EM=std::malloc(sizeof(Events));
    if(!FM||!EM){std::free(FM);std::free(EM);return false;}
    StrategyFrames=new(FM) Frames();StrategyEvents=new(EM) Events();
    bStrategyEnabled.store(true,std::memory_order_release);
    return true;
}

bool FSimRecording::RecordStrategyEvent(const SimStrategyEvent& Event)
{
    if(!bStrategyEnabled.load(std::memory_order_acquire))return false;
    return StrategyEvents->Reserve(1)&&StrategyEvents->PushReserved(Event);
}

uint64 FSimRecording::StrategyEventCount() const
{
    return StrategyEvents?StrategyEvents->SizeWritten():0;
}

bool FSimRecording::RecordStrategyFrame(const FSimStrategyFrame& Frame)
{
    if(!bStrategyEnabled.load(std::memory_order_acquire)||StrategyFrames->SizeWritten()!=size_t(Written)
        ||Frame.EventEnd!=StrategyEventCount())return false;
    return StrategyFrames->Reserve(1)&&StrategyFrames->PushReserved(Frame);
}

bool FSimRecording::HasStrategyTyreWindow(uint32 Compound) const
{
    return Compound>0&&Compound<UE_ARRAY_COUNT(StrategyWindows)&&StrategyWindowKnown[Compound];
}
bool FSimRecording::SetStrategyTyreWindow(uint32 Compound,const SimTyreWindow& Window)
{
    if(Compound==0||Compound>=UE_ARRAY_COUNT(StrategyWindows)
        ||!FMath::IsFinite(Window.t_opt_c)||!FMath::IsFinite(Window.d_t_cold_c)||!FMath::IsFinite(Window.d_t_hot_c))return false;
    if(StrategyWindowKnown[Compound])
    {
        const auto& Old=StrategyWindows[Compound];
        return Old.t_opt_c==Window.t_opt_c&&Old.d_t_cold_c==Window.d_t_cold_c&&Old.d_t_hot_c==Window.d_t_hot_c;
    }
    // A catalogue entry is immutable after the first frame referring to it is published.
    StrategyWindows[Compound]=Window;
    StrategyWindowKnown[Compound]=true;
    return true;
}
const FSimStrategyFrame* FSimRecording::GetStrategyFrame(int64 Index) const
{
    if(Index<0||Index>=NumPublished()||!bStrategyEnabled.load(std::memory_order_acquire))return nullptr;
    return StrategyFrames->Read(static_cast<size_t>(Index));
}
const SimStrategyEvent* FSimRecording::GetStrategyEvent(uint64 Index,int64 FrameIndex) const
{
    const auto* Frame=GetStrategyFrame(FrameIndex);
    return Frame&&Index<Frame->EventEnd?StrategyEvents->Read(static_cast<size_t>(Index)):nullptr;
}
const SimTyreWindow& FSimRecording::GetTyreWindow(int64 FrameIndex,uint32 Car) const
{
    check(Car<SimMaxCars);
    const auto* Frame=GetStrategyFrame(FrameIndex);
    if(Frame&&Frame->Cars[Car].Compound>0&&Frame->Cars[Car].Compound<UE_ARRAY_COUNT(StrategyWindows))
        return StrategyWindows[Frame->Cars[Car].Compound];
    return TyreWindow[Car];
}
