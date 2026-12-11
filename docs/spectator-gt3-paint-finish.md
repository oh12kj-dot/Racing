# GT3 exterior finish
The five-car-family paint pass separates coloured pigment from a clearer top coat instead of using the same bright glossy response on every body. Colour identity and race numbers are retained. Ordinary paint has a restrained metallic base; the subtler accent stays in linear colour instead of a painted-in vertical shadow. Exterior carbon/rear aero, tyre rubber, machined rims and exhaust stainless are tuned on their actual component material instances, without editing mesh positions or light behavior.

Reference: the manufacturer's front, flank and rear imagery in [GT3 body surfaces and rear fascia](spectator-gt3-body-rear-sculpt.md). Compare by material, not by copying the much darker studio exposure around some real vehicles. Avoid artificially dark number boards or changing the sun to improve one viewing angle.

Apply only the material cook using the Windows project's `tools/ue_python/finish_grid_materials.py` with `RACE_GRID_FINISH_REPORT` set to a diagnostic JSON destination. Launch the existing 24-car setup with identical lighting and front/rear cameras. Save/load settings, geometry and the physics DLL are not part of this change.
