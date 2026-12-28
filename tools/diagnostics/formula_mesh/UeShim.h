// Just enough of the engine's types to run the car's own mesh code outside the engine.
#pragma once
#define UE_DOUBLE_PI 3.141592653589793238462643383279502884
#include <cmath>
#include <cstdint>
#include <vector>
#include <algorithm>
#include <initializer_list>
#include <cstdio>
using int16=int16_t; using int32=int32_t; using uint8=uint8_t; using uint32=uint32_t; using int64=int64_t;
#define TEXT(x) x
#define PI 3.1415926535897932
#define UE_ARRAY_COUNT(a) (sizeof(a)/sizeof((a)[0]))
struct FVector{ double X=0,Y=0,Z=0; FVector(){} FVector(double a,double b,double c):X(a),Y(b),Z(c){} explicit FVector(double a):X(a),Y(a),Z(a){}
 static const FVector ZeroVector;
 FVector operator+(FVector o)const{return{X+o.X,Y+o.Y,Z+o.Z};} FVector operator-(FVector o)const{return{X-o.X,Y-o.Y,Z-o.Z};} FVector operator-()const{return{-X,-Y,-Z};}
 FVector operator*(double s)const{return{X*s,Y*s,Z*s};} FVector operator*(FVector o)const{return{X*o.X,Y*o.Y,Z*o.Z};} FVector operator/(double s)const{return{X/s,Y/s,Z/s};}
 FVector& operator*=(FVector o){X*=o.X;Y*=o.Y;Z*=o.Z;return*this;} FVector operator/(FVector o)const{return{X/o.X,Y/o.Y,Z/o.Z};} FVector& operator+=(FVector o){X+=o.X;Y+=o.Y;Z+=o.Z;return*this;} double operator|(FVector o)const{return X*o.X+Y*o.Y+Z*o.Z;}
 double SizeSquared()const{return X*X+Y*Y+Z*Z;} double Size()const{return std::sqrt(SizeSquared());}
 FVector GetSafeNormal()const{double q=SizeSquared();return q<1e-8?FVector():*this*(1/std::sqrt(q));}
 static FVector CrossProduct(FVector a,FVector b){return{a.Y*b.Z-a.Z*b.Y,a.Z*b.X-a.X*b.Z,a.X*b.Y-a.Y*b.X};}
 static double DotProduct(FVector a,FVector b){return a|b;} static double Dist(FVector a,FVector b){return(a-b).Size();} };
inline const FVector FVector::ZeroVector;
inline FVector operator*(double s,FVector v){return v*s;}
struct FVector2D{ double X=0,Y=0; FVector2D(){} FVector2D(double a,double b):X(a),Y(b){} FVector2D operator+(FVector2D o)const{return{X+o.X,Y+o.Y};} FVector2D operator-(FVector2D o)const{return{X-o.X,Y-o.Y};} FVector2D operator*(double s)const{return{X*s,Y*s};} };
struct FColor{ uint8 R=0,G=0,B=0,A=255; FColor(){} constexpr FColor(int r,int g,int b,int a=255):R(uint8(r)),G(uint8(g)),B(uint8(b)),A(uint8(a)){} };
struct FLinearColor{ float R=0,G=0,B=0,A=1; FLinearColor(){} FLinearColor(float r,float g,float b,float a=1):R(r),G(g),B(b),A(a){} FColor ToFColor(bool)const{return FColor(int(R*255+.5f),int(G*255+.5f),int(B*255+.5f),int(A*255+.5f));} static FLinearColor FromSRGBColor(FColor c){FLinearColor o;o.R=c.R/255.f;o.G=c.G/255.f;o.B=c.B/255.f;o.A=c.A/255.f;return o;} };
#include <functional>
#include <type_traits>
template<class T>using TFunctionRef=const std::function<T>&;
template<class T>struct TArray{ std::vector<T> v; TArray(){} TArray(std::initializer_list<T> l):v(l){} auto begin()const{return v.begin();} auto end()const{return v.end();} int32 Add(const T&x){v.push_back(x);return int32(v.size())-1;} int32 Num()const{return int32(v.size());} void Reserve(int32 n){v.reserve(n);} T&operator[](int32 i){return v[i];} const T&operator[](int32 i)const{return v[i];} void Append(std::initializer_list<T> l){v.insert(v.end(),l);} auto begin(){return v.begin();} auto end(){return v.end();} };
template<class T> void Swap(T&a,T&b){std::swap(a,b);}
struct FMath{ static double Cos(double a){return std::cos(a);} static double Sin(double a){return std::sin(a);} static double Pow(double a,double b){return std::pow(a,b);} static double Exp(double a){return std::exp(a);} static double Sqrt(double a){return std::sqrt(a);} static double Atan2(double a,double b){return std::atan2(a,b);} static double Square(double a){return a*a;}
 template<class T>static T Abs(T a){return a<0?-a:a;} static double Sign(double a){return a>0?1:a<0?-1:0;}
 template<class T>static T Min(T a,T b){return a<b?a:b;} template<class T>static T Max(T a,T b){return a>b?a:b;} template<class T>static T Clamp(T x,T a,T b){return x<a?a:x>b?b:x;} template<class T>static T Lerp(T a,T b,double t){return a+(b-a)*t;} static int32 RoundToInt(double a){return int32(std::floor(a+.5));} };
