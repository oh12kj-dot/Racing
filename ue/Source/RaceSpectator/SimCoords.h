#pragma once

#include "CoreMinimal.h"

/**
 * The single sim -> UE coordinate conversion (PLAN APP1 §1-6).
 *
 * sim-math world: right-handed, +Y up, metres. UE: left-handed, +Z up, centimetres.
 * Position: (x, y, z)_sim -> (x, z, y)_UE * 100, the same mapping as
 * tools/ue_python/build_scene.py `_sim_to_ue(x, z, y)`.
 *
 * Rotation: the axis swap P (y <-> z) is a reflection, so a rotation matrix maps as
 * M_UE = P M_sim P. For a quaternion (v, w) the rotation axis is a pseudovector and
 * becomes -P v with the same angle: (qx, qy, qz, qw)_sim -> (-qx, -qz, -qy, qw)_UE.
 * Check: a sim yaw of +theta about +Y turns +X toward -Z, which is UE -Y, i.e. UE yaw -theta,
 * matching build_scene/bake_sim_ffi's yaw = atan2(dz, dx) on the position delta.
 * Car-local axes (+X forward, +Y up, +Z right) land on UE forward / up / right.
 */
namespace SimCoords
{
	inline FVector ToUeLocation(const double P[3])
	{
		return FVector(P[0] * 100.0, P[2] * 100.0, P[1] * 100.0);
	}

	inline FQuat ToUeRotation(const double Q[4])
	{
		return FQuat(-Q[0], -Q[2], -Q[1], Q[3]).GetNormalized();
	}
}
