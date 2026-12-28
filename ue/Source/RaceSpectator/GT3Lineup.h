#pragma once

#include "CoreMinimal.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "GT3Roster.h"

/** Puts the wanted GT3 model on every grid slot. The cooked level holds one car per slot in a fixed order of models
 *  (4, 4, 8, 4 and 4 of the five); any other line-up moves those cars and copies them where there are too few.
 *  Runs before anything is painted, scaled or bound, so a copy is as the level made it. */
namespace GT3Lineup
{
    using FParts = TArray<TWeakObjectPtr<AActor>>;

    inline int32 StyleOf(const FParts& Parts)
    {
        static constexpr const TCHAR* Assets[]={TEXT("gt_grid_crest"),TEXT("gt_grid_flare"),TEXT("gt_grid_ridge"),TEXT("gt_grid_mesa"),TEXT("gt_grid_ion")};
        static_assert(UE_ARRAY_COUNT(Assets)==UE_ARRAY_COUNT(GT3Roster::DisplayNames));
        for (const auto& Weak : Parts)
        {
            const auto* Actor=Cast<AStaticMeshActor>(Weak.Get());
            const UStaticMesh* Mesh=Actor ? Actor->GetStaticMeshComponent()->GetStaticMesh() : nullptr;
            if (!Mesh) continue;
            const FString Path=Mesh->GetPathName();
            for (int32 S=0;S<UE_ARRAY_COUNT(Assets);++S) if (Path.Contains(Assets[S])) return S;
        }
        return INDEX_NONE;
    }

    inline void Hide(const FParts& Parts)
    {
        for (const auto& Weak : Parts) if (AActor* Actor=Weak.Get()) Actor->SetActorHiddenInGame(true);
    }

    /** Empty where a part could not be copied. */
    inline FParts Copy(UWorld& World,const FParts& Source)
    {
        FParts Made;
        for (const auto& Weak : Source)
        {
            AActor* From=Weak.Get();
            if (!From) return {};
            FActorSpawnParameters How;
            How.Template=From;
            How.SpawnCollisionHandlingOverride=ESpawnActorCollisionHandlingMethod::AlwaysSpawn;
            AActor* To=World.SpawnActor<AActor>(From->GetClass(),FTransform::Identity,How);
            if (!To) return {};
            To->SetActorTransform(From->GetActorTransform());
            To->SetActorHiddenInGame(false);
            Made.Add(To);
        }
        return Made;
    }

    /** Groups: the parts of each slot's car, changed in place. Wanted: a model per car in the race, INDEX_NONE for a
     *  car of another class; its slot and those after the last car stay empty. */
    inline bool Arrange(UWorld& World,TArray<FParts>& Groups,const TArray<int32>& Wanted,int32& Copies)
    {
        Copies=0;
        const TArray<FParts> Level=Groups;
        TArray<int32> Styles;
        for (const auto& Parts : Level) Styles.Add(StyleOf(Parts));
        TArray<bool> Used;
        Used.Init(false,Level.Num());
        for (int32 C=0;C<Level.Num();++C) Used[C]=Wanted.IsValidIndex(C) && Styles[C]!=INDEX_NONE && Styles[C]==Wanted[C];
        for (int32 C=0;C<Level.Num();++C)
        {
            if (Used[C]) continue;
            Groups[C].Reset();
        }
        for (int32 C=0;C<Wanted.Num();++C)
        {
            if (!Groups.IsValidIndex(C)) return false;
            if (Wanted[C]==INDEX_NONE) continue;
            if (!Groups[C].IsEmpty()) continue;
            int32 From=INDEX_NONE;
            for (int32 I=0;I<Level.Num() && From==INDEX_NONE;++I) if (!Used[I] && Styles[I]==Wanted[C]) From=I;
            if (From!=INDEX_NONE) { Used[From]=true; Groups[C]=Level[From]; continue; }
            From=Styles.Find(Wanted[C]);
            if (From==INDEX_NONE) return false;
            Groups[C]=Copy(World,Level[From]);
            if (Groups[C].IsEmpty()) return false;
            ++Copies;
        }
        for (int32 C=0;C<Level.Num();++C) if (!Used[C]) Hide(Level[C]);
        return true;
    }
}
