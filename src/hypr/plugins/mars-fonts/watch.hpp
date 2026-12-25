#pragma once
// Fonts that change while Hyprland runs: a thread watches the font folders and has all of Hyprland's text use the new list.

namespace mars_fonts {

    void watchFonts();
    void stopWatchingFonts();

}
