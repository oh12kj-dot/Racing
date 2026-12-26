#pragma once
// Extra stand-ins on top of tools/diagnostics/spectator_banks/stub for the venue-liveliness harness.
#include <string>
#include <cstring>
using FVector3d = FVector;
struct FString { std::string s; FString(){} FString(const char* c):s(c){} bool operator==(const char* o)const{return s==o;} bool operator==(const FString& o)const{return s==o.s;} };
struct FVenueWallPoint { FVector3d Bottom, Top, Inward; double S = 0.0; };
struct FVenueWall { FString Id; bool bLeft = false; bool bKeepLegacyBoards = false; TArray<FVenueWallPoint> Points; };
