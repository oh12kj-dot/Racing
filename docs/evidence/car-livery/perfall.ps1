$A="C:\AI\App_Dev\Racing\target\app1\package_Shipping_a49c12b7f4234e4dbdfe477afd42931b\Windows\RaceSpectator.exe"
$B="C:\AI\App_Dev\Racing\target\app1\package_Shipping_31e3bb0aa7ec4ef1874f9e316f25afb8\Windows\RaceSpectator.exe"
$R="C:\AI\App_Dev\Racing\target\car-livery-1219\perf2"
foreach ($i in 1,2,3) {
  & powershell -NoProfile -ExecutionPolicy Bypass -File C:\AI\App_Dev\Racing\target\car-livery-1219\perf.ps1 -Exe $A -Out "$R\dry_A$i"
  & powershell -NoProfile -ExecutionPolicy Bypass -File C:\AI\App_Dev\Racing\target\car-livery-1219\perf.ps1 -Exe $B -Out "$R\dry_B$i"
}
foreach ($i in 1,2) {
  & powershell -NoProfile -ExecutionPolicy Bypass -File C:\AI\App_Dev\Racing\target\car-livery-1219\perf.ps1 -Exe $A -Out "$R\rain_A$i" -Extra "-SimAppLightRain"
  & powershell -NoProfile -ExecutionPolicy Bypass -File C:\AI\App_Dev\Racing\target\car-livery-1219\perf.ps1 -Exe $B -Out "$R\rain_B$i" -Extra "-SimAppLightRain"
}
"ALLDONE"
