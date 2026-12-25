#include "expected.hpp"
#include "modes.hpp"

namespace mars_float {

    namespace {

        PHLWORKSPACE opensOn() {
            const auto MONITOR = Desktop::focusState()->monitor();
            if (!MONITOR)
                return nullptr;
            return MONITOR->m_activeSpecialWorkspace ? MONITOR->m_activeSpecialWorkspace : MONITOR->m_activeWorkspace;
        }

    }

    void expectFloating(const PHLWINDOW& w) {
        std::erase_if(g_expected, [](const PHLWINDOWREF& ref) { return ref.expired(); });
        const auto WS = opensOn();
        if (w->backend().isX11() || !WS || modeOf(WS) != eMode::FLOATING)
            return;
        w->windowTarget()->setFloatingInitial(true);
        g_expected.push_back(w);
    }

    void confirmFloating(const PHLWINDOW& w) {
        if (!std::erase_if(g_expected, [&](const PHLWINDOWREF& ref) { return ref == w; }))
            return;
        if (onFloatingWorkspace(w) || w->suggestsFloat() || w->m_ruleApplicator->static_.floating.value_or(false))
            return;
        w->windowTarget()->setFloatingInitial(false);
        w->m_state &= ~Desktop::View::WINDOW_STATE_PINNED;
    }

    void dropExpected() {
        for (const auto& ref : g_expected)
            if (const auto W = ref.lock(); W && !W->mapped())
                W->windowTarget()->setFloatingInitial(false);
        g_expected.clear();
    }

}
