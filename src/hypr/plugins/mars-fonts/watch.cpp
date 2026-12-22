// Fonts that change while Hyprland runs: a thread watches the font folders and has all of Hyprland's text use the new list.
#include "watch.hpp"
#include "common.hpp"
#include "font_list.hpp"

#include <hyprland/src/Compositor.hpp>
#include <hyprland/src/managers/VersionKeeperManager.hpp>
#include <hyprland/src/render/AsyncResourceGatherer.hpp>
#include <pango/pangocairo.h>
#include <pango/pangofc-fontmap.h>

#include <algorithm>
#include <cerrno>
#include <chrono>
#include <memory>
#include <mutex>
#include <thread>
#include <utility>

#include <poll.h>
#include <sys/eventfd.h>

namespace mars_fonts {

    using Hyprutils::OS::CFileDescriptor;

    constexpr auto QUIET = std::chrono::milliseconds{300};

    void usePangoFontsAgain() {
        pango_fc_font_map_config_changed(PANGO_FC_FONT_MAP(pango_cairo_font_map_get_default()));
    }

    // Pango keeps a font map per thread, and Hyprland draws some text on its resource worker. The worker
    // may be drawing with the old list, so that one lives until this job, which comes after that text.
    class CWorkerFontsJob : public Hyprgraphics::IAsyncResource {
      public:
        explicit CWorkerFontsJob(Fonts old) : m_old(std::move(old)) {}

        void render() override {
            usePangoFontsAgain();
            m_old.reset();
        }

      private:
        Fonts m_old;
    };

    struct SFontWatch {
        std::jthread                                             thread;
        CFileDescriptor                                          stop; // wakes the thread to see it was asked to stop
        CFileDescriptor                                          ready;
        wl_event_source*                                         source = nullptr;
        std::mutex                                               mutex;
        Fonts                                                    fonts; // read by the thread, not yet in use
        Hyprutils::Memory::CAtomicSharedPointer<CWorkerFontsJob> workerJob;
    };

    std::unique_ptr<SFontWatch> g_fontWatch;

    void watchLoop(std::stop_token stop, SFontWatch& state, CFontFolders folders) {
        using namespace std::chrono;
        pollfd fds[] = {{state.stop.get(), POLLIN, 0}, {folders.fd(), POLLIN, 0}};
        auto   readAt = steady_clock::now() + QUIET;
        while (true) {
            const auto LEFT = ceil<milliseconds>(readAt - steady_clock::now()).count();
            if (poll(fds, 2, folders.changed() ? std::max<int>(LEFT, 0) : -1) < 0 && errno != EINTR)
                return;
            if (stop.stop_requested())
                return;
            if (folders.readEvents())
                readAt = steady_clock::now() + QUIET;
            if (!folders.changed() || steady_clock::now() < readAt)
                continue;
            auto fonts = folders.read(stop);
            if (!fonts)
                continue;
            folders.watch(fonts.get());
            if (folders.changed())
                continue;
            std::lock_guard lock{state.mutex};
            state.fonts = std::move(fonts);
            eventfd_write(state.ready.get(), 1);
        }
    }

    int onFontsRead(int fd, uint32_t, void*) {
        eventfd_t count = 0;
        eventfd_read(fd, &count);
        Fonts fonts;
        {
            std::lock_guard lock{g_fontWatch->mutex};
            fonts = std::move(g_fontWatch->fonts);
        }
        if (!fonts)
            return 0;
        Fonts old{FcConfigReference(nullptr)};
        FcConfigSetCurrent(fonts.get());
        usePangoFontsAgain();
        if (g_pAsyncResourceGatherer) {
            g_fontWatch->workerJob = Hyprutils::Memory::makeAtomicShared<CWorkerFontsJob>(std::move(old));
            g_pAsyncResourceGatherer->enqueue(g_fontWatch->workerJob);
        }
        return 0;
    }

    void watchFonts() {
        const Fonts  CURRENT{FcConfigReference(nullptr)};
        CFontFolders folders;
        auto         state = std::make_unique<SFontWatch>();
        state->stop        = CFileDescriptor{eventfd(0, EFD_CLOEXEC | EFD_NONBLOCK)};
        state->ready       = CFileDescriptor{eventfd(0, EFD_CLOEXEC | EFD_NONBLOCK)};
        if (CURRENT && folders.fd() >= 0 && state->stop.isValid() && state->ready.isValid())
            state->source = wl_event_loop_add_fd(g_pCompositor->m_wlEventLoop, state->ready.get(), WL_EVENT_READABLE, onFontsRead, nullptr);
        if (!state->source) {
            HyprlandAPI::addNotification(PHANDLE, "[mars-fonts] could not watch the font folders; text may turn into boxes after a font change", CHyprColor{1.0, 0.2, 0.2, 1.0}, 5000);
            return;
        }
        folders.watch(CURRENT.get());
        // While Hyprland starts (it makes its version keeper after loading plugins) it has only just read
        // its list. After a reload of the plugin, fontconfig's check would miss a file written in place
        // or a folder removed in between, so everything is read again.
        if (!g_pVersionKeeperMgr && FcConfigUptoDate(CURRENT.get()))
            folders.countAsRead();
        g_fontWatch         = std::move(state);
        g_fontWatch->thread = std::jthread{watchLoop, std::ref(*g_fontWatch), std::move(folders)};
    }

    // The job's code is in this plugin, so the worker has to have let go of it. `await` returns when the
    // job has run; the worker drops its reference once it is through the jobs it took with it.
    void finishWorkerJob(SFontWatch& state) {
        if (!state.workerJob)
            return;
        g_pAsyncResourceGatherer->await(state.workerJob);
        while (state.workerJob.strongRef() > 1)
            std::this_thread::sleep_for(std::chrono::microseconds{100});
        state.workerJob.reset();
    }

    void stopWatchingFonts() {
        if (!g_fontWatch)
            return;
        g_fontWatch->thread.request_stop();
        eventfd_write(g_fontWatch->stop.get(), 1);
        g_fontWatch->thread.join();
        wl_event_source_remove(g_fontWatch->source);
        finishWorkerJob(*g_fontWatch);
        g_fontWatch.reset();
    }

}
