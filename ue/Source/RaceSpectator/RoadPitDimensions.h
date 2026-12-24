#pragma once
// Centimetres, populated from the selected physics spec at pit initialization.
struct FRoadPitDimensions
{
    double Width=0.,Height=0.,Wheelbase=0.,FrontOverhang=0.,RearOverhang=0.;
    double Ride[2]={},Radius[2]={},HalfWidth[2]={},RimRadius[2]={},Track[2]={};
    double FrontFraction=.5;
};
