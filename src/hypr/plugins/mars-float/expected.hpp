// A window about to open on a floating workspace counts as floating before its first configure, so
// Hyprland lets its app choose a size instead of giving it a tile's.
#pragma once
#include "common.hpp"

namespace mars_float {

    inline std::vector<PHLWINDOWREF> g_expected;

    void expectFloating(const PHLWINDOW& w);
    void confirmFloating(const PHLWINDOW& w);
    void dropExpected();

}
