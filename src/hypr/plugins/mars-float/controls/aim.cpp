#include "aim.hpp"
#include "buttons.hpp"

#include <hyprland/src/desktop/state/ViewHitTester.hpp>
#include <hyprland/src/desktop/state/ViewState.hpp>
#include <hyprland/src/desktop/view/LayerSurface.hpp>
#include <hyprland/src/managers/SessionLockManager.hpp>
#include <hyprland/src/protocols/InputCapture.hpp>
#include <hyprland/src/state/MonitorState.hpp>
#include <hyprland/protocols/wlr-layer-shell-unstable-v1.hpp>

#include <array>

namespace mars_float::controls {

    namespace {

        bool inputIsElsewhere() {
            return g_pSessionLockManager->isSessionLocked() || PROTO::inputCapture->isCaptured();
        }

        bool coveredByLayer(const Vector2D& pos) {
            const auto MONITOR = State::monitorState()->query().vec(pos).run();
            if (!MONITOR)
                return true;
            const auto HIT = Desktop::viewState()->hitTest();
            Vector2D   local;
            PHLLS      layer;
            if (HIT.layerPopupSurfaceAt(pos, MONITOR, &local, &layer))
                return true;
            return std::ranges::any_of(std::array{ZWLR_LAYER_SHELL_V1_LAYER_OVERLAY, ZWLR_LAYER_SHELL_V1_LAYER_TOP},
                                       [&](auto level) { return HIT.layerSurfaceAt(pos, &MONITOR->m_layerSurfaceLayers[level], &local, &layer) && !layer->isHiddenByFullscreen(MONITOR); });
        }

    }

    PHLWINDOW anyWindowUnder(const Vector2D& pos) {
        using namespace Desktop::View;
        if (inputIsElsewhere() || coveredByLayer(pos))
            return nullptr;
        return Desktop::viewState()->hitTest().windowAt(pos, RESERVED_EXTENTS | INPUT_EXTENTS | ALLOW_FLOATING);
    }

    PHLWINDOW windowUnder(const Vector2D& pos) {
        const auto W = anyWindowUnder(pos);
        return W && takesControls(W) ? W : nullptr;
    }

}
