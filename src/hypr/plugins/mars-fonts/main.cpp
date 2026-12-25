// mars-fonts: the text Hyprland draws itself follows the installed fonts when they change.
#include "common.hpp"
#include "watch.hpp"
#include "mars_hypr/version.hpp"

using namespace mars_fonts;

APICALL EXPORT std::string PLUGIN_API_VERSION() {
    return HYPRLAND_API_VERSION;
}

APICALL EXPORT PLUGIN_DESCRIPTION_INFO PLUGIN_INIT(HANDLE handle) {
    PHANDLE = handle;

    mars_hypr::requireSameHyprland(PLUGIN);
    watchFonts();

    return {PLUGIN, "the text Hyprland draws itself follows the installed fonts when they change", "marsian", "0.1"};
}

APICALL EXPORT void PLUGIN_EXIT() {
    stopWatchingFonts();
}
