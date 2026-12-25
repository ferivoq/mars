// mars_hypr: whether something drawn above every window (the lock screen, a bar, a panel, a menu of one) has the pointer at a spot.
#pragma once

#include <hyprland/src/includes.hpp>
#include <hyprland/src/desktop/state/ViewHitTester.hpp>
#include <hyprland/src/desktop/state/ViewState.hpp>
#include <hyprland/src/desktop/view/LayerSurface.hpp>
#include <hyprland/src/managers/SessionLockManager.hpp>
#include <hyprland/src/output/Monitor.hpp>
#include <hyprland/src/protocols/InputCapture.hpp>
#include <hyprland/src/state/MonitorState.hpp>
#include <hyprland/protocols/wlr-layer-shell-unstable-v1.hpp>

#include <algorithm>
#include <array>

#pragma GCC visibility push(hidden)

namespace mars_hypr {

    inline bool coveredByLayer(const Vector2D& pos) {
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

    inline bool aboveWindowsAt(const Vector2D& pos) {
        return g_pSessionLockManager->isSessionLocked() || PROTO::inputCapture->isCaptured() || coveredByLayer(pos);
    }

}

#pragma GCC visibility pop
