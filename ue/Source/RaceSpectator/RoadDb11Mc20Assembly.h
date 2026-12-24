#pragma once
struct FEuroCoach
{
    FMesh M,Glass,Stop;
    FOpticalHardware Optics;
    FVector PlatePos;
    bool Mc;
    FColor Paint;
    FEuroCoach(bool Mc20,FColor C):Mc(Mc20),Paint(C){}
    int32 Build()
    {
        const FSculptBody& Body=Mc?RoadSculptData::Mc20:RoadSculptData::Db11;
        FSculptedShell Form;
        // The Aston wears the AMR lime on its splitter, sill and diffuser edges.
        if(!Form.Unpack(Body,Paint,M,Glass,Stop,Optics,Mc?FSculptedShell::Amber:EuroRoad::AmrEdge)) return INDEX_NONE;
        PlatePos=Body.Plate;
        const EuroRoad::FSkin Skin(Mc);
        CabinMirror(M,Mc?FVector(31.,0.,118.4):FVector(14.,0.,120.2),5);
        const int32 Start=M.P.Num();
        EuroRoad::Cabin(M,Skin);
        if(Mc)
        {
            // Engine bay seen through the glazed lid.
            M.Loft({{-172.,30.,68.,75.},{-159.,31.,66.,80.},{-114.,31.,66.,84.},
                {-105.,29.,67.,79.}},Carbon,.66,32);
            for(double Side:{-1.,1.})
            {
                M.Rod({-160.,Side*19.,74.},{-109.,Side*20.,80.},2.05,EuroRoad::Matrix,16);
                M.Rod({-156.,Side*10.,77.},{-113.,Side*10.,81.},1.30,EuroRoad::Satin,16);
            }
        }
        Form.Tuck(M,Start,Mc?16.4:19.6);
        return Start;
    }
};
