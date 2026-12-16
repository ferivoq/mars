// mars-clicks: tells core that a key or button went down or up, never which key, for key and click sounds.
#include "common.hpp"
#include "listeners.hpp"
#include "mars_hypr/version.hpp"

using namespace mars_clicks;

namespace mars_clicks {

    // the listeners' own callbacks can be on the stack here, so the socket closes with the plugin
    void disableAfterError(const char* where, const char* what) noexcept {
        mars_hypr::turnOffAfterError(PHANDLE, PLUGIN, g_broken, where, what, [] {});
    }

}

APICALL EXPORT std::string PLUGIN_API_VERSION() {
    return HYPRLAND_API_VERSION;
}

APICALL EXPORT PLUGIN_DESCRIPTION_INFO PLUGIN_INIT(HANDLE handle) {
    PHANDLE = handle;

    mars_hypr::requireSameHyprland(PLUGIN);
    openSocket();

    return {PLUGIN, "tells core that a key or button was pressed, never which key, for key and click sounds", "marsian", "0.1"};
}

APICALL EXPORT void PLUGIN_EXIT() {
    closeSocket();
}
