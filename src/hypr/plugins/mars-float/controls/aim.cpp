#include "aim.hpp"
#include "buttons.hpp"
#include "mars_hypr/above_windows.hpp"

namespace mars_float::controls {

    PHLWINDOW anyWindowUnder(const Vector2D& pos) {
        using namespace Desktop::View;
        if (mars_hypr::aboveWindowsAt(pos))
            return nullptr;
        return Desktop::viewState()->hitTest().windowAt(pos, RESERVED_EXTENTS | INPUT_EXTENTS | ALLOW_FLOATING);
    }

    PHLWINDOW windowUnder(const Vector2D& pos) {
        const auto W = anyWindowUnder(pos);
        return W && takesControls(W) ? W : nullptr;
    }

}
