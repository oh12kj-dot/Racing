#include "SimRecording.h"

FSimRecording::FSimRecording(int64 InMaxFrames)
	: Capacity(FMath::Max<int64>(1, InMaxFrames))
{
	const int64 NumChunks = (Capacity + FramesPerChunk - 1) / FramesPerChunk;
	Chunks.SetNumZeroed(static_cast<int32>(NumChunks));
}

FSimRecording::~FSimRecording()
{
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

void FSimRecording::Publish()
{
	++Written;
	Published.store(Written, std::memory_order_release);
}

const FSimFrame& FSimRecording::Get(int64 Index) const
{
	check(Index >= 0 && Index < NumPublished());
	return Chunks[static_cast<int32>(Index / FramesPerChunk)][Index % FramesPerChunk];
}
