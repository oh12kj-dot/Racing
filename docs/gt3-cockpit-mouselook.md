# Cockpit mouse look (previous right-drag implementation)

Superseded by [FPS mouse look and rear trim](gt3-cockpit-rear-fps.md).

Press I and right-drag in the scene to look around; release to free the pointer and
use the replay controls. R restores the original aim. I, C, A and V exit cockpit
look or reset its aim; turning the help panel on releases capture. Looking around
works while paused and keeps the camera at the passenger-side viewpoint.
Tested the Shipping candidate through the launcher. Script injects right press, relative pointer movement and release into the actual HUD handlers, and R/C/I via the player input stack. Default/restored, right/up and rear screenshots were inspected; gamepad/Windows physical input are not simulated by these tests. Camera does not alter the replay and is anchored in car space. Rear survey in crest/flare/ridge: all have no rear seating, body-colour sides, broad simplified deck and portions of the steel cage; rear perspective exposes a lack of detailed bulkhead/seat mounts/harness anchors. The rear models were not changed in this release.
