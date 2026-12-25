#pragma once
// The font list as the files are now, and the folders it comes from (fontconfig and inotify only).

#include <hyprutils/os/FileDescriptor.hpp>

#include <fontconfig/fontconfig.h>
#include <sys/inotify.h>

#include <filesystem>
#include <memory>
#include <set>
#include <stop_token>
#include <unordered_map>

namespace mars_fonts {

    struct SConfigDrop {
        void operator()(FcConfig* fonts) const {
            FcConfigDestroy(fonts);
        }
    };
    using Fonts = std::unique_ptr<FcConfig, SConfigDrop>;

    class CFontFolders {
      public:
        CFontFolders();

        int fd() const;

        // Folders that weren't watched before count as changed: they may have been since `fonts` was read.
        void  watch(FcConfig* fonts);
        void  countAsRead();
        bool  changed() const;
        // True when one of the events waiting was about fonts.
        bool  readEvents();
        // The list with every changed folder scanned again, in which each file's path is spelled in a
        // way only this version of the file has. Null when fontconfig's settings can't be read, or when asked to stop.
        Fonts read(std::stop_token stop = {});

      private:
        struct SWatch {
            std::set<std::filesystem::path> fontFolders; // every path fontconfig knows this folder by
            std::set<std::string>           waitedFor;   // names of folders that don't exist yet
            bool                            all = false; // any event matters, not only those names
        };

        void watchFolder(std::filesystem::path folder, bool fonts);
        bool matters(const inotify_event& event);

        Hyprutils::OS::CFileDescriptor  m_fd;
        std::unordered_map<int, SWatch> m_watches;
        std::set<std::filesystem::path> m_changedFolders;
        bool                            m_changed = false;
    };

}
