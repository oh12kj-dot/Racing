
from pathlib import Path
def edit(path,a,b):
 p=Path(path); s=p.read_text(encoding='utf-8'); assert a in s,(path,a); p.write_text(s.replace(a,b,1),encoding='utf-8')
edit('crates/sim-ffi/src/lib.rs','    #[cfg(test)]\n    impl SimRace {','''    /// Signed longitudinal tyre slip; negative under braking, -1 at a true lock.
    /// Airborne or invalid wheels report zero, in FL/FR/RL/RR order.
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct SimWheelBrakeSlip {
        /// Four signed longitudinal slip ratios per car.
        pub ratio: [f32; 4],
    }

    /// Read wheel slip directly from the solver, separately from combined visual grip usage.
    ///
    /// # Safety
    /// Valid race pointer; out has room for cap records; written is writable.
    #[no_mangle]
    pub unsafe extern "C" fn sim_race_wheel_brake_slip(
        race: *const SimRace, out: *mut SimWheelBrakeSlip, cap: u32, written: *mut u32,
    ) -> i32 {
        if race.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_HANDLE;
        }
        if out.is_null() || written.is_null() {
            set_last_error(FfiError::NullPointer);
            return SIM_ERR_NULL_OUTPUT;
        }
        let world = unsafe { &*race }.inner.world();
        let n = world.vehicles().len().min(cap as usize);
        for (i, entry) in world.vehicles().iter().take(n).enumerate() {
            let mut sample = SimWheelBrakeSlip::default();
            for (j, wheel) in entry.vehicle.state().wheels.iter().enumerate() {
                if wheel.grounded && wheel.load > 300. && wheel.slip_ratio.is_finite() {
                    sample.ratio[j] = wheel.slip_ratio.clamp(-1., 1.) as f32;
                }
            }
            unsafe { std::ptr::write(out.add(i), sample) };
        }
        unsafe { std::ptr::write(written, n as u32) };
        SIM_OK
    }

    #[cfg(test)]
    impl SimRace {''')
stem='ue/Source/RaceSpectator/'
edit(stem+'SimRecording.h','    uint16 WheelAudio[SimMaxCars][4];','''    uint16 WheelAudio[SimMaxCars][4];
    // Negative longitudinal solver slip only, NOT lateral angle (1 unit = 1/255).
    uint8 BrakeSlip[SimMaxCars][4];''')
edit(stem+'SimWorker.h','    decltype(&sim_race_surfaces) ReadSurfaces=nullptr;','''    decltype(&sim_race_surfaces) ReadSurfaces=nullptr;
    decltype(&sim_race_wheel_brake_slip) ReadBrakeSlip=nullptr;''')
edit(stem+'SimWorker.cpp','    F.bWheelAudio=false;','''    F.bWheelAudio=false;
    FMemory::Memzero(F.BrakeSlip);''')
edit(stem+'SimWorker.cpp','    F.bWheelAudio=true;','''    F.bWheelAudio=true;
    if (ReadBrakeSlip)
    {
        SimWheelBrakeSlip Slips[SimMaxCars]{};
        uint32 Count=0;
        if (ReadBrakeSlip(Race,Slips,SimMaxCars,&Count)==SIM_OK && Count==F.CarCount)
            for (uint32 C=0; C<F.CarCount; ++C)
                for (int32 W=0; W<4; ++W)
                    F.BrakeSlip[C][W]=uint8(FMath::RoundToInt(FMath::Clamp(-Slips[C].ratio[W],0.f,1.f)*255.f));
    }''')
edit(stem+'SimWorker.cpp','            FPlatformProcess::GetDllExport(SurfaceDll,TEXT("sim_race_surfaces")));','''            FPlatformProcess::GetDllExport(SurfaceDll,TEXT("sim_race_surfaces")));
        ReadBrakeSlip=reinterpret_cast<decltype(ReadBrakeSlip)>(
            FPlatformProcess::GetDllExport(SurfaceDll,TEXT("sim_race_wheel_brake_slip")));''')

