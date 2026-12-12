#pragma once

#include "HAL/CriticalSection.h"
#include "Misc/ScopeLock.h"
#include "Sound/SoundWaveProcedural.h"
#include "RaceOutputWave.generated.h"

// The base reset drains its TQueue on the caller (game) thread, while base
// generation drains the same queue on a mixer worker. TQueue has one consumer;
// serialize those short operations so a seek, a cut or a mute cannot race it.
UCLASS()
class URaceOutputWave : public USoundWaveProcedural
{
    GENERATED_BODY()
public:
    virtual int32 GeneratePCMData(uint8* PCMData, int32 SamplesNeeded) override
    {
        FScopeLock Guard(&QueueGuard);
        return Super::GeneratePCMData(PCMData,SamplesNeeded);
    }
    void QueueRaceAudio(const uint8* Data,int32 Bytes)
    {
        FScopeLock Guard(&QueueGuard);
        Super::QueueAudio(Data,Bytes);
    }
    void ResetRaceAudio()
    {
        FScopeLock Guard(&QueueGuard);
        Super::ResetAudio();
    }
private:
    FCriticalSection QueueGuard;
};
