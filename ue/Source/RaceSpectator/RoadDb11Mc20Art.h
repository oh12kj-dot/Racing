#pragma once
// Cm in axle-centred UE coordinates. Included in RoadArt following the
// optical/cabin primitives. See docs/road-db11-mc20-reference.md.
namespace EuroRoad
{
    inline constexpr HeroRoad::FStation DbSide[]={
        // Tail re-measured on a true side photo and two rear 3/4 photos
        // (2026-12-20): aeroblade lip ~92 cm, lamps ~84-86 cm.
        {-235.1,82.,24.,87.,90.},{-224.,87.,18.,89.5,92.},{-200.,93.,16.,91.,93.},
        {-173.,96.2,15.,91.8,92.4},{-140.25,97.5,15.8,92.2,90.},{-110.,96.5,16.,90.,87.},
        {-80.,94.5,16.,87.,85.},{-50.,92.,15.8,84.8,85.7},{-15.,91.,16.1,83.8,84.6},
        {24.,92.,17.1,84.2,86.3},{57.,92.6,17.5,85.9,89.2},{90.,94.7,18.1,84.6,88.3},
        {119.,96.9,18.3,85.8,86.6},{140.25,97.15,18.2,86.7,86.3},
        {167.,96.2,17.9,85.9,83.3},{192.,93.,18.2,81.5,79.1},
        {212.,88.1,19.,73.6,73.2},{239.9,85.5,19.8,64.5,66.6}};
    inline constexpr HeroRoad::FStation McSide[]={
        // Tail re-measured in three rear photos (2026-12-20): deck edge
        // ~83 cm, lamps ~75 cm, black lower ~55 cm over the ground.
        {-238.8,83.3,21.4,80.5,83.},{-226.,89.6,15.5,83.,85.},
        {-204.,93.7,13.7,85.5,86.},{-171.,96.5,13.4,88.,86.5},
        {-135.,98.25,13.4,91.7,85.9},{-109.,96.5,12.7,91.,87.6},{-83.,93.7,12.4,88.,84.9},
        {-56.,91.,12.5,84.1,82.9},{-19.,90.,12.9,80.6,81.7},{19.,91.,13.3,78.5,80.8},
        {52.,93.,14.2,79.4,81.2},{88.,95.3,14.7,79.9,81.1},{112.,97.2,14.6,81.,80.9},
        {135.,98.21,14.6,81.4,79.9},{161.,96.5,14.6,79.3,76.8},
        {181.,94.1,14.6,74.8,71.9},{207.,91.1,14.8,66.3,63.9},{228.1,85.,15.8,55.2,58.8}};
    inline constexpr HeroRoad::FCanopy DbRoof[]={
        {-174.,-174.,67.6,67.6,92.4},{-154.,-154.,71.3,64.7,99.},
        {-135.,-135.,73.6,62.8,107.5},{-115.,-115.,77.1,60.2,117.5},
        {-85.,-85.,79.8,59.6,126.2},{-53.,-53.,80.,60.1,129.},
        {-23.,-23.,79.5,60.9,128.4},{-5.,-5.,78.5,61.5,125.},{21.,21.,77.3,64.7,115.},
        {46.,46.,74.7,68.2,104.},{72.,72.,73.,73.,88.2}};
    inline constexpr HeroRoad::FCanopy McRoof[]={
        {-204.,-204.,67.8,67.8,86.},{-176.,-176.,71.2,64.,91.5},
        {-141.,-141.,74.6,59.3,103.4},{-102.,-102.,76.3,57.3,117.9},
        {-78.,-78.,76.4,58.7,121.6},{-53.,-53.,76.1,60.7,122.4},
        {-23.,-23.,76.2,61.7,122.0},{1.,1.,77.,63.,120.34},
        {25.,25.,78.,65.6,115.4},{47.,47.,78.3,69.7,107.2},
        {73.,73.,78.6,73.,93.9},{104.,104.,79.,79.,81.1}};
    inline const FColor Under(28,31,34,167), Soft(55,57,60,202), GlassTone(127,150,173,61);
    inline const FColor LampCover(191,207,219,48), LensDark(33,40,47,141), Garnet(149,24,38,141);
    inline const FColor OffRed(106,13,29,133), LitRed(255,29,31,19), IceLamp(197,216,220,63);
    inline const FColor Satin(107,111,117,144), Matrix(36,40,45,160), Lime(145,160,37,106), Blue(51,80,102,111);
    struct FSpan { double Low, High; };
    struct FLandmark { double X,Low,High; };
    struct FOpening { const FLandmark* Rows; int32 Count; };
    template<int N> constexpr FOpening Opening(const FLandmark (&R)[N]) { return {R,N}; }
    inline FSpan Bounds(FOpening A,double K)
    {
        const BodyBuck::TStation<FLandmark> At(A.Rows,A.Count,K);
        return {At.Read(&FLandmark::Low),At.Read(&FLandmark::High)};
    }
    // The fitted Y fractions follow the body rather than the perspective
    // of either validation shot. See docs/road-four-sol-photo-fit.md.
    inline constexpr FLandmark DbMouth[]={{0.,.188,.754},{.27,.191,.751},{.49,.214,.670},
        {.62,.248,.581},{.72,.299,.506},{.763,.370,.437},{.774,.395,.398}};
    // AMR lower mesh is one continuous, rising chin opening, not two
    // isolated slots under a body-coloured blanking plate.
    inline constexpr FLandmark DbCooler[]={{0.,.035,.131},{.32,.044,.143},{.55,.056,.158},
        {.727,.070,.210},{.839,.101,.258},{.921,.170,.274},{.950,.214,.247},{.956,.222,.225}};
    inline constexpr FLandmark McMouth[]={{0.,.122,.678},{.24,.127,.669},{.44,.163,.655},
        {.532,.217,.620},{.598,.279,.574},{.635,.362,.515},{.652,.427,.445}};
    // Small inboard tips run beneath the grille. At the outer shoulder the
    // taller aperture follows the bumper relief rather than staying a slit.
    inline constexpr FLandmark McCooler[]={{.535,.049,.077},{.573,.063,.144},{.633,.082,.278},
        {.697,.101,.382},{.775,.110,.449},{.853,.102,.448},{.901,.128,.369},{.942,.187,.209}};
    inline constexpr FLandmark DbTail[]={{.365,.698,.710},{.443,.708,.729},{.558,.722,.762},
        {.709,.742,.801},{.838,.773,.864},{.929,.817,.928},{.966,.864,.911},{.980,.888,.896}};
    // MC20 lamps: blunt, ~12 cm tall inner end beside the plate, tapering
    // up and out to the wing (rear photos 01/07/30, 2026-12-20).
    inline constexpr FLandmark McTail[]={{.300,.680,.740},{.330,.625,.800},{.45,.625,.825},
        {.611,.655,.845},{.742,.700,.865},{.860,.750,.893},{.955,.810,.915},{.970,.845,.902}};
    inline constexpr FLandmark DbLower[]={{0.,.019,.285},{.32,.028,.31},{.51,.055,.352},
        {.72,.108,.356},{.824,.158,.315},{.886,.218,.249}};
    // Full-width black lower with a flat top ~55 cm (V .57), wrapping
    // down only at the corners, as in all three rear photos.
    inline constexpr FLandmark McLower[]={{0.,.028,.570},{.255,.030,.570},{.380,.034,.568},
        {.496,.040,.565},{.620,.050,.560},{.755,.070,.550},{.847,.100,.530},
        {.911,.150,.490},{.950,.210,.430}};
    // The lenses live on the bonnet/wing, not as objects stuck on the
    // bumper. x is a chassis station and interval bounds are half-lateral U.
    // Axial photo: both cover cutouts are longer vertically than a tear-
    // drop inset. The MC20's long straight inner edge and rounded outer
    // transom are different from the Aston's tapered swept inner tip.
    inline constexpr FLandmark DbHead[]={{155.,.919,.934},{163.,.877,.963},{174.,.822,.968},
        {186.,.751,.956},{197.,.692,.906},{207.,.657,.859},{215.,.665,.798},
        {222.,.693,.753},{228.,.712,.730},{230.,.719,.722}};
    inline constexpr FLandmark McHead[]={{141.,.892,.924},{149.,.843,.957},{160.,.795,.962},
        {174.,.744,.957},{187.,.716,.937},{199.,.697,.903},{209.,.681,.863},
        {216.,.683,.806},{220.,.703,.760},{223.,.718,.734},{224.,.725,.729}};
    inline constexpr FLandmark DbBonnetGills[]={{107.,.42,.451},{116.,.426,.492},{130.,.445,.513},
        {143.,.47,.518},{155.,.493,.515}};
    inline constexpr FLandmark McBonnetGills[]={{106.,.48,.51},{115.,.46,.595},{129.,.464,.637},
        {143.,.502,.641},{151.,.571,.624}};
    // Side aperture is expressed with the side wall's own Z coordinate.
    // The true rear-side air throat is inside the continuous carbon sill;
    // it is neither the full dark rocker nor one floating black oval.
    inline constexpr FLandmark McIntake[]={{-90.,.037,.040},{-87.,.043,.080},
        {-79.,.045,.128},{-67.,.062,.196},{-55.,.083,.252},{-47.,.104,.226},
        {-41.,.139,.179},{-38.,.156,.160}};
    inline constexpr FLandmark McQuarterDuct[]={{-116.,.85,.864},{-111.,.832,.90},{-101.,.846,.941},{-91.,.88,.931},{-86.,.902,.907}};
    inline constexpr FLandmark DbGill[]={{71.,.669,.688},{79.,.648,.717},{94.,.667,.761},
        {104.,.706,.792},{110.,.76,.799}};
}

#include "RoadDb11Mc20Skin.h"
#include "RoadDb11Mc20Ends.h"
#include "RoadDb11Mc20Cabin.h"
#include "RoadDb11Mc20Wheels.h"
#include "RoadDb11Mc20Sill.h"
#include "RoadDb11Mc20Assembly.h"
