// mars-fonts: tests for the font list, in font folders of its own (files added, replaced, overwritten, written slowly,
// changed twice in a second, folders made later, paths); make test. Needs the Liberation fonts.
#include "../font_list.hpp"

#include <poll.h>
#include <sys/stat.h>
#include <unistd.h>

#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <map>
#include <string>

using namespace mars_fonts;
namespace fs = std::filesystem;

namespace {

    const fs::path LIBERATION = "/usr/share/fonts/liberation";
    const fs::path MONO = LIBERATION / "LiberationMono-Regular.ttf", SERIF = LIBERATION / "LiberationSerif-Regular.ttf", SANS = LIBERATION / "LiberationSans-Regular.ttf";

    int      g_failures = 0;
    int      g_checks   = 0;
    fs::path g_root;

    using List = std::map<std::string, std::string>; // real path to "family @ path in the list"

    void expect(const std::string& name, bool ok) {
        g_checks++;
        if (ok)
            return;
        g_failures++;
        std::printf("FAIL %s\n", name.c_str());
    }

    List listOf(FcConfig* fonts) {
        List  out;
        auto* set = FcConfigGetFonts(fonts, FcSetSystem);
        for (int i = 0; set && i < set->nfont; ++i) {
            FcChar8 *file = nullptr, *family = nullptr;
            FcPatternGetString(set->fonts[i], FC_FILE, 0, &file);
            FcPatternGetString(set->fonts[i], FC_FAMILY, 0, &family);
            const std::string PATH = reinterpret_cast<const char*>(file);
            out[fs::canonical(PATH).filename()] = std::string{reinterpret_cast<const char*>(family)} + " @ " + PATH;
        }
        return out;
    }

    bool has(const List& list, const std::string& file, const std::string& family) {
        return list.contains(file) && list.at(file).starts_with(family + " @ ");
    }

    void write(const fs::path& to, const fs::path& from, size_t bytes = std::string::npos) {
        std::ifstream     in{from, std::ios::binary};
        const std::string ALL{std::istreambuf_iterator<char>{in}, {}};
        std::ofstream{to, std::ios::binary | std::ios::trunc} << ALL.substr(0, bytes);
    }

    void replace(const fs::path& to, const fs::path& from) {
        write(g_root / "new", from);
        fs::rename(g_root / "new", to);
    }

    bool waitForChange(CFontFolders& folders) {
        pollfd fd{folders.fd(), POLLIN, 0};
        return poll(&fd, 1, 200) > 0 && folders.readEvents();
    }

    List readAll(CFontFolders& folders) {
        Fonts fonts;
        do {
            fonts = folders.read();
            folders.watch(fonts.get());
        } while (folders.changed());
        return listOf(fonts.get());
    }

}

int main() {
    char path[] = "/tmp/mars-font-list-XXXXXX";
    g_root      = mkdtemp(path);
    const auto FONTS = g_root / "fonts", LATER = g_root / "data" / "later", LOST = g_root / "home" / "share" / "fonts";
    fs::create_directories(FONTS);
    fs::create_directories(LOST.parent_path());
    std::ofstream{g_root / "fonts.conf"} << "<?xml version=\"1.0\"?><!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\"><fontconfig><dir>" << FONTS.string() << "</dir><dir>"
                                         << LATER.string() << "</dir><dir>" << LOST.string() << "</dir><cachedir>" << (g_root / "cache").string() << "</cachedir></fontconfig>";
    setenv("FONTCONFIG_FILE", (g_root / "fonts.conf").c_str(), 1);
    write(FONTS / "a.ttf", MONO);

    CFontFolders folders;
    Fonts        start{FcInitLoadConfigAndFonts()};
    folders.watch(start.get());
    expect("folders not watched before count as changed", folders.changed());
    folders.countAsRead();
    expect("nothing changed once counted as read", !folders.changed() && !waitForChange(folders));

    auto before = readAll(folders);
    expect("the font that was there", has(before, "a.ttf", "Liberation Mono"));
    expect("reading causes no change", !waitForChange(folders));

    write(FONTS / "b.ttf", SANS);
    expect("a new font is noticed", waitForChange(folders));
    auto list = readAll(folders);
    expect("a new font is in the list", has(list, "b.ttf", "Liberation Sans"));
    expect("an untouched font keeps its path", list["a.ttf"] == before["a.ttf"]);

    sleep(2);
    before = readAll(folders);
    write(FONTS / "a.ttf", SERIF);
    expect("a font written in place is noticed", waitForChange(folders));
    list = readAll(folders);
    expect("a font written in place is read again", has(list, "a.ttf", "Liberation Serif"));

    before = list;
    replace(FONTS / "a.ttf", SERIF);
    waitForChange(folders);
    list = readAll(folders);
    expect("the same font under the same name, but another file, has another path", has(list, "a.ttf", "Liberation Serif") && list["a.ttf"] != before["a.ttf"]);

    write(FONTS / "slow.ttf", MONO, 1000);
    waitForChange(folders);
    expect("half a font is not in the list", !readAll(folders).contains("slow.ttf"));
    sleep(2);
    write(FONTS / "slow.ttf", MONO);
    expect("the rest of a font is noticed", waitForChange(folders));
    expect("a font written slowly is in the list", has(readAll(folders), "slow.ttf", "Liberation Mono"));

    bool all = true;
    for (int i = 0; i < 20; ++i) {
        const auto NAME = "quick" + std::to_string(i) + ".ttf";
        write(FONTS / NAME, SANS);
        all &= waitForChange(folders) && readAll(folders).contains(NAME);
        fs::remove(FONTS / NAME);
        all &= waitForChange(folders) && !readAll(folders).contains(NAME);
    }
    expect("changes within a second are all read", all);

    fs::create_directories(g_root / "data");
    waitForChange(folders);
    readAll(folders);
    write(g_root / "data" / "unrelated", MONO);
    expect("other files next to a folder waited for don't matter", !waitForChange(folders));
    fs::create_directories(LATER / "sub");
    write(LATER / "sub" / "c.ttf", SERIF);
    expect("a font folder made later is noticed", waitForChange(folders));
    expect("a font in it is in the list", has(readAll(folders), "c.ttf", "Liberation Serif"));
    write(LATER / "sub" / "d.ttf", MONO);
    expect("a font added to it is noticed", waitForChange(folders));
    expect("a font added to it is in the list", has(readAll(folders), "d.ttf", "Liberation Mono"));

    fs::remove_all(LATER);
    waitForChange(folders);
    expect("a font folder taken away", !readAll(folders).contains("c.ttf"));

    fs::remove_all(LOST.parent_path());
    expect("a folder waited in that goes away is noticed", waitForChange(folders));
    readAll(folders);
    fs::create_directories(LOST);
    write(LOST / "e.ttf", SERIF);
    expect("a font folder made after that is noticed", waitForChange(folders));
    expect("a font in it is in the list too", has(readAll(folders), "e.ttf", "Liberation Serif"));

    std::stop_source stop;
    stop.request_stop();
    write(FONTS / "f.ttf", MONO);
    waitForChange(folders);
    expect("reading stops when asked to", !folders.read(stop.get_token()));

    start.reset();
    fs::remove_all(g_root);
    std::printf("%d checks, %d failed\n", g_checks, g_failures);
    return g_failures ? 1 : 0;
}
