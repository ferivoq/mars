// The font list as the files are now, and the folders it comes from (fontconfig and inotify only).
#include "font_list.hpp"

#include <sys/stat.h>
#include <unistd.h>

#include <cerrno>
#include <cstdio>
#include <cstring>
#include <format>
#include <string>
#include <utility>

namespace mars_fonts {

    constexpr uint32_t GONE_EVENTS = IN_DELETE_SELF | IN_MOVE_SELF;
    constexpr uint32_t WAIT_EVENTS = IN_CREATE | IN_MOVED_TO | GONE_EVENTS;
    constexpr uint32_t FONT_EVENTS = WAIT_EVENTS | IN_DELETE | IN_MOVED_FROM | IN_MODIFY | IN_CLOSE_WRITE;
    // A folder can be both waited in and watched for fonts, so a second watch only adds events.
    constexpr uint32_t WATCH_FLAGS = IN_ONLYDIR | IN_MASK_ADD;

    void eachPath(FcStrList* list, auto&& fn) {
        if (!list)
            return;
        while (const auto* PATH = FcStrListNext(list))
            fn(std::filesystem::path{reinterpret_cast<const char*>(PATH)});
        FcStrListDone(list);
    }

    // The same file under a path cairo hasn't seen. cairo knows font files by path and keeps them open,
    // so under its old path a replaced file would be drawn with the old one's shapes.
    std::string pathOfVersion(const std::string& file, const struct stat& st) {
        const auto VERSION = std::hash<std::string>{}(std::format("{}:{}:{}:{}.{}", st.st_dev, st.st_ino, st.st_size, st.st_ctim.tv_sec, st.st_ctim.tv_nsec));
        const auto SLASH   = file.rfind('/');
        auto       path    = file.substr(0, SLASH);
        for (int bit = 0; bit < 32; ++bit)
            path += VERSION >> bit & 1 ? "/." : "/";
        return path + file.substr(SLASH);
    }

    // fontconfig asks callers not to change this set, but has no other way to give a font another path.
    // It is safe on a config nobody else has yet: each entry is swapped for a changed copy.
    void spellPathsByVersion(FcConfig* fonts) {
        auto* const LIST = FcConfigGetFonts(fonts, FcSetSystem);
        for (int i = 0; LIST && i < LIST->nfont; ++i) {
            FcChar8*    file = nullptr;
            struct stat st;
            if (FcPatternGetString(LIST->fonts[i], FC_FILE, 0, &file) != FcResultMatch || stat(reinterpret_cast<const char*>(file), &st) != 0)
                continue;
            const auto  PATH = pathOfVersion(reinterpret_cast<const char*>(file), st);
            auto* const FONT = FcPatternDuplicate(LIST->fonts[i]);
            if (!FONT)
                continue;
            FcPatternDel(FONT, FC_FILE);
            FcPatternAddString(FONT, FC_FILE, reinterpret_cast<const FcChar8*>(PATH.c_str()));
            FcPatternDestroy(LIST->fonts[i]);
            LIST->fonts[i] = FONT;
        }
    }

    CFontFolders::CFontFolders() : m_fd(inotify_init1(IN_CLOEXEC | IN_NONBLOCK)) {}

    int CFontFolders::fd() const {
        return m_fd.get();
    }

    void CFontFolders::watch(FcConfig* fonts) {
        eachPath(FcConfigGetFontDirs(fonts), [this](const auto& folder) { watchFolder(folder, true); });
        eachPath(FcConfigGetConfigDirs(fonts), [this](const auto& folder) { watchFolder(folder, false); });
        eachPath(FcConfigGetConfigFiles(fonts), [this](const auto& file) { watchFolder(file.parent_path(), false); });
    }

    void CFontFolders::countAsRead() {
        m_changed = false;
        m_changedFolders.clear();
    }

    bool CFontFolders::changed() const {
        return m_changed;
    }

    // A folder that doesn't exist yet is waited for in the nearest one above it that does.
    void CFontFolders::watchFolder(std::filesystem::path folder, bool fonts) {
        std::string waitedFor;
        int         id = -1;
        while ((id = inotify_add_watch(m_fd.get(), folder.c_str(), (waitedFor.empty() ? FONT_EVENTS : WAIT_EVENTS) | WATCH_FLAGS)) < 0 && errno == ENOENT && folder.has_relative_path()) {
            waitedFor = folder.filename();
            folder    = folder.parent_path();
        }
        if (id < 0) {
            std::fprintf(stderr, "[mars-fonts] can't watch %s for font changes: %s\n", folder.c_str(), std::strerror(errno));
            return;
        }
        auto& watch = m_watches[id];
        if (!waitedFor.empty()) {
            m_changed |= watch.waitedFor.insert(waitedFor).second;
            return;
        }
        m_changed |= !std::exchange(watch.all, true);
        if (fonts && watch.fontFolders.insert(folder).second) {
            m_changedFolders.insert(folder);
            m_changed = true;
        }
    }

    bool CFontFolders::matters(const inotify_event& event) {
        if (event.mask & IN_Q_OVERFLOW) {
            for (const auto& [id, watch] : m_watches)
                m_changedFolders.insert(watch.fontFolders.begin(), watch.fontFolders.end());
            return true;
        }
        const auto WATCH = m_watches.find(event.wd);
        if (WATCH == m_watches.end())
            return false;
        const auto& [fontFolders, waitedFor, all] = WATCH->second;
        m_changedFolders.insert(fontFolders.begin(), fontFolders.end());
        return all || event.mask & GONE_EVENTS || (event.len && waitedFor.contains(event.name));
    }

    bool CFontFolders::readEvents() {
        alignas(inotify_event) char buffer[4096];
        bool                        matter = false;
        for (ssize_t size; (size = ::read(m_fd.get(), buffer, sizeof(buffer))) > 0;) {
            for (ssize_t at = 0; at < size;) {
                const auto* EVENT = reinterpret_cast<const inotify_event*>(buffer + at);
                at += sizeof(inotify_event) + EVENT->len;
                matter |= matters(*EVENT);
                if (EVENT->mask & IN_IGNORED)
                    m_watches.erase(EVENT->wd);
            }
        }
        m_changed |= matter;
        return matter;
    }

    Fonts CFontFolders::read(std::stop_token stop) {
        const auto FOLDERS = std::exchange(m_changedFolders, {});
        m_changed          = false;
        Fonts fonts{FcInitLoadConfig()};
        if (!fonts)
            return nullptr;
        // fontconfig keeps what it found in a folder until the folder's date changes, in whole seconds:
        // it misses a file written in place and a second change within a second.
        for (const auto& folder : FOLDERS) {
            if (stop.stop_requested())
                return nullptr;
            if (auto* const FOUND = FcDirCacheRead(reinterpret_cast<const FcChar8*>(folder.c_str()), FcTrue, fonts.get()))
                FcDirCacheUnload(FOUND);
        }
        if (!FcConfigBuildFonts(fonts.get()))
            return nullptr;
        spellPathsByVersion(fonts.get());
        FcConfigSetRescanInterval(fonts.get(), 0);
        return fonts;
    }

}
