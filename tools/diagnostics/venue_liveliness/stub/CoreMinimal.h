#pragma once
#include <cmath>
#include <vector>
#include <map>
#include <algorithm>
#include <functional>
#include <limits>
#include <initializer_list>
#include <cstdint>
#include <utility>
using int32=int32_t; using uint32=uint32_t; using int8=int8_t; using uint8=uint8_t; using int64=int64_t;
using TCHAR=char;
#define TEXT(x) x
#define UE_ARRAY_COUNT(a) (int32)(sizeof(a)/sizeof((a)[0]))
#define INDEX_NONE (-1)
#define UE_PI 3.14159265358979323846
#define PI UE_PI
#define check(x)
template<class T> void Swap(T& a,T& b){ std::swap(a,b); }
template<class T> struct TNumericLimits { static T Max(){return std::numeric_limits<T>::max();} static T Min(){return std::numeric_limits<T>::min();} static T Lowest(){return std::numeric_limits<T>::lowest();} static T QuietNaN(){return std::numeric_limits<T>::quiet_NaN();} };
struct FMath {
  template<class T> static T Clamp(T v,T a,T b){ return v<a?a:(v>b?b:v);}
  template<class T> static T Min(T a,T b){return a<b?a:b;} template<class T> static T Max(T a,T b){return a>b?a:b;}
  template<class T> static T Abs(T a){return a<0?-a:a;}
  template<class T> static T Square(T a){return a*a;}
  static double Sin(double a){return std::sin(a);} static double Cos(double a){return std::cos(a);}
  static double Sqrt(double a){return std::sqrt(a);} static double Exp(double a){return std::exp(a);}
  static int32 CeilToInt(double a){return (int32)std::ceil(a);} static int32 FloorToInt(double a){return (int32)std::floor(a);}
  static int32 RoundToInt(double a){return (int32)std::lround(a);}
  static bool IsFinite(double a){return std::isfinite(a);}
  static double Fmod(double a,double b){return std::fmod(a,b);}
  template<class T> static T Min3(T a,T b,T c){return Min(Min(a,b),c);} template<class T> static T Max3(T a,T b,T c){return Max(Max(a,b),c);}
  static double Atan2(double y,double x){return std::atan2(y,x);} static double Pow(double a,double b){return std::pow(a,b);}
  template<class T,class U> static T Lerp(const T& a,const T& b,U t){ return a+(b-a)*t; }
  static double SmoothStep(double a,double b,double x){ double t=Clamp((x-a)/(b-a),0.0,1.0); return t*t*(3-2*t);}
};
struct FVector { double X=0,Y=0,Z=0; FVector(){} FVector(double x,double y,double z):X(x),Y(y),Z(z){} explicit FVector(double v):X(v),Y(v),Z(v){}
  FVector operator+(const FVector&o)const{return {X+o.X,Y+o.Y,Z+o.Z};} FVector operator-(const FVector&o)const{return {X-o.X,Y-o.Y,Z-o.Z};}
  FVector operator*(double s)const{return {X*s,Y*s,Z*s};} FVector operator/(double s)const{return {X/s,Y/s,Z/s};} FVector operator-()const{return {-X,-Y,-Z};}
  FVector& operator+=(const FVector&o){X+=o.X;Y+=o.Y;Z+=o.Z;return *this;}
  double Size()const{return std::sqrt(X*X+Y*Y+Z*Z);} double SizeSquared()const{return X*X+Y*Y+Z*Z;} double Size2D()const{return std::sqrt(X*X+Y*Y);}
  FVector& operator-=(const FVector&o){X-=o.X;Y-=o.Y;Z-=o.Z;return *this;} FVector& operator*=(double k){X*=k;Y*=k;Z*=k;return *this;} FVector operator*(const FVector&o)const{return {X*o.X,Y*o.Y,Z*o.Z};}
  static double DistSquared(const FVector&a,const FVector&b){return (a-b).SizeSquared();}
  FVector GetSafeNormal()const{double s=Size(); return s<1e-8?FVector():(*this)/s;}
  FVector GetSafeNormal2D()const{double s=std::sqrt(X*X+Y*Y); return s<1e-8?FVector():FVector(X/s,Y/s,0);}
  bool IsNearlyZero()const{return Size()<1e-4;}
  static FVector CrossProduct(const FVector&a,const FVector&b){return {a.Y*b.Z-a.Z*b.Y,a.Z*b.X-a.X*b.Z,a.X*b.Y-a.Y*b.X};}
  static double Dist(const FVector&a,const FVector&b){return (a-b).Size();}
  static double DotProduct(const FVector&a,const FVector&b){return a.X*b.X+a.Y*b.Y+a.Z*b.Z;}
  static const FVector UpVector, ZeroVector, ForwardVector, RightVector;
};
inline const FVector FVector::UpVector(0,0,1); inline const FVector FVector::ZeroVector(0,0,0); inline const FVector FVector::ForwardVector(1,0,0); inline const FVector FVector::RightVector(0,1,0);
inline FVector operator*(double s,const FVector&v){return v*s;}
struct FVector2D { double X=0,Y=0; FVector2D(){} FVector2D(double x,double y):X(x),Y(y){} FVector2D operator*(double s)const{return {X*s,Y*s};} };
struct FLinearColor { float R=0,G=0,B=0,A=1; FLinearColor(){} FLinearColor(float r,float g,float b,float a=1):R(r),G(g),B(b),A(a){}
  FLinearColor operator+(const FLinearColor&o)const{return {R+o.R,G+o.G,B+o.B,A+o.A};} FLinearColor operator-(const FLinearColor&o)const{return {R-o.R,G-o.G,B-o.B,A-o.A};}
  FLinearColor operator*(float s)const{return {R*s,G*s,B*s,A*s};} };
struct FIntPoint { int32 X=0,Y=0; FIntPoint(){} FIntPoint(int32 x,int32 y):X(x),Y(y){} bool operator<(const FIntPoint&o)const{return X<o.X||(X==o.X&&Y<o.Y);} };
template<class T> struct TArray { std::vector<T> v;
  int32 Add(const T& x){v.push_back(x);return (int32)v.size()-1;}
  void Append(std::initializer_list<T> l){v.insert(v.end(),l);}
  int32 Num()const{return (int32)v.size();} bool IsEmpty()const{return v.empty();}
  T& operator[](int32 i){return v[i];} const T& operator[](int32 i)const{return v[i];}
  T& Last(){return v.back();} const T& Last()const{return v.back();}
  bool IsValidIndex(int32 i)const{return i>=0&&i<(int32)v.size();}
  int32 Find(const T& x)const{ for(size_t i=0;i<v.size();++i) if(v[i]==x) return (int32)i; return INDEX_NONE; }
  int32 AddDefaulted(){ v.emplace_back(); return (int32)v.size()-1; } T& AddDefaulted_GetRef(){ v.emplace_back(); return v.back(); }
  template<class P> const T* FindByPredicate(P p)const{ for(auto& x:v) if(p(x)) return &x; return nullptr; }
  template<class P> T* FindByPredicate(P p){ for(auto& x:v) if(p(x)) return &x; return nullptr; }
  void Reserve(int32 n){v.reserve(n);} void Init(const T& x,int32 n){v.assign(n,x);} void Append(const TArray& o){v.insert(v.end(),o.v.begin(),o.v.end());}
  T* GetData(){return v.data();}
  template<class P> void Sort(P p){std::sort(v.begin(),v.end(),p);} void SetNum(int32 n){v.resize(n);} void Reset(){v.clear();}
  auto begin(){return v.begin();} auto end(){return v.end();} auto begin()const{return v.begin();} auto end()const{return v.end();} };
template<class K,class V> struct TPair { K Key; V Value; };
template<class K,class V> struct TMap { std::map<K,V> m;
  V& FindOrAdd(const K& k){return m[k];}
  struct It { typename std::map<K,V>::const_iterator i; bool operator!=(const It&o)const{return i!=o.i;} void operator++(){++i;} TPair<K,V> operator*()const{return {i->first,i->second};} };
  It begin()const{return {m.begin()};} It end()const{return {m.end()};} };
