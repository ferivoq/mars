// Tells the shell when the touchpad is touched after a pause, as marstouch>> lines on Hyprland's event socket.
#pragma once

namespace mars_swipe {

void touchStart();
void touchStop();
bool touchAwaited();
void touched();

}
