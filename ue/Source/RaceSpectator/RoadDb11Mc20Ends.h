#pragma once
namespace EuroRoad
{
    // Openings in a formed panel: rolled lip and recessed floor share its surface.
    template<class At> inline FVector Sample(FOpening A,At Point,double U,double V,double Z)
    {
        const double S=FMath::Lerp(A.Rows[0].X,A.Rows[A.Count-1].X,U);
        const auto B=Bounds(A,S);
        return Point(S,FMath::Lerp(B.Low,B.High,V),Z);
    }
    template<class At> inline void Lip(FMesh& M,FOpening A,At Pt,double Depth,FColor Ink,bool Flip,
        bool CloseStart=true,bool CloseEnd=true)
    {
        const auto P=[&](double U,double T,double D) {return Sample(A,Pt,U,T,D);};
        for(double V:{0.,1.})
            Strip(M,0.,1.,30,6,Flip==(V==0.),[&](double U,double T) {
                return P(U,V,T*Depth);
            },Ink);
        for(double U:{0.,1.})
            if(U==0.?CloseStart:CloseEnd)
                Strip(M,0.,1.,9,6,Flip==(U==1.),[&](double V,double T) {
                    return P(U,V,T*Depth);
                },Ink);
    }
    template<class At> inline void Well(FMesh& M,FOpening A,At Pt,double D,FColor Ink,bool Flip)
    {
        Strip(M,0.,1.,30,9,Flip,[&](double U,double V){return Sample(A,Pt,U,V,D);},Ink);
    }
}
