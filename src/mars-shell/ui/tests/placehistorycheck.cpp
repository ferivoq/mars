#include <cstdio>

#include "design/placehistory.h"

namespace {

int wrong = 0;

void expect(const char *what, bool right) {
    if (right)
        return;
    ++wrong;
    std::printf("DIFF %s\n", what);
}

QString here(const PlaceHistory &history) {
    return history.current().value("place").toString();
}

QStringList chosenHere(const PlaceHistory &history) {
    return history.current().value("chosen").toStringList();
}

void see(PlaceHistory &history, const QString &place, const QString &folder,
         const QStringList &chosen, bool moved = true, bool arrowed = false) {
    history.note({{"place", place}, {"folder", folder}, {"chosen", chosen}}, arrowed, moved);
}

void see(PlaceHistory &history, const QString &folder) {
    see(history, folder, folder, {});
}

void arrow(PlaceHistory &history, const QString &place) {
    see(history, place, "/a", {place}, true, true);
}

}

int main() {
    {
        PlaceHistory history;
        expect("an empty history goes nowhere",
               !history.step(-1) && !history.step(1) && history.current().isEmpty());
        see(history, "/a");
        expect("the first folder is no move", !history.canGoBack() && !history.canGoForward());
        see(history, "/a", "/a", {"/a/f"});
        expect("a choice is no move", !history.canGoBack());
        see(history, "/b");
        expect("a folder is a move", history.canGoBack() && !history.canGoForward());
        expect("back returns to the folder", history.step(-1) && here(history) == "/a");
        expect("with the choice it had", chosenHere(history) == QStringList{"/a/f"});
        expect("and forward opens up", !history.canGoBack() && history.canGoForward());
        see(history, "/a", "/a", {"/a/g"});
        expect("a choice keeps the way forward", history.canGoForward());
        see(history, "/c");
        expect("a move drops the way forward", !history.canGoForward() && !history.step(1));
        expect("back skips what was dropped",
               history.step(-1) && here(history) == "/a" && !history.canGoBack());
    }
    {
        PlaceHistory history;
        see(history, "/a");
        see(history, "/a/b", "/a", {"/a/b"});
        expect("a folder opened as the next column is a move", history.canGoBack());
        see(history, "/a/b");
        expect("going into the open column is not",
               history.step(-1) && here(history) == "/a" && !history.canGoBack());
    }
    {
        PlaceHistory history;
        see(history, "/z");
        see(history, "/a", "/a", {"/a/b"});
        see(history, "/a/b", "/a", {"/a/b"});
        expect("a chosen folder that opens by itself takes its folder's place",
               history.step(-1) && here(history) == "/z");
        history.step(1);
        see(history, "/a", "/a", {"/a/b"});
        expect("so does one that closes by itself", history.step(-1) && here(history) == "/z");
    }
    {
        PlaceHistory history;
        see(history, "/a");
        see(history, "/a/b", "/a", {"/a/b"});
        see(history, "/a", "/a", {}, false);
        expect("a move that isn't the user's leaves no step to the same place",
               !history.canGoBack());
        see(history, "/c");
        expect("one step back passes both",
               history.step(-1) && here(history) == "/a" && !history.canGoBack());
    }
    {
        PlaceHistory history;
        see(history, "/a");
        arrow(history, "/a/b");
        arrow(history, "/a/c");
        arrow(history, "/a/d");
        expect("a run of arrows is one step",
               history.step(-1) && here(history) == "/a" && !history.canGoBack());
        expect("to where it ended", history.step(1) && here(history) == "/a/d");
        see(history, "/a/e", "/a", {"/a/e"});
        arrow(history, "/a/f");
        expect("a folder clicked on the way keeps its own step",
               history.step(-1) && here(history) == "/a/e" && history.step(-1) &&
                   here(history) == "/a/d");
    }
    {
        PlaceHistory history;
        see(history, "");
        see(history, "trash", "", {});
        expect("places without a folder are places", history.canGoBack());
        expect("and are told apart", history.step(-1) && here(history).isEmpty() &&
                                         history.step(1) && here(history) == "trash");
    }
    {
        PlaceHistory history;
        int told = 0;
        QObject::connect(&history, &PlaceHistory::canGoBackChanged, &history, [&told] { ++told; });
        for (int at = 0; at < PlaceHistory::kMostPlaces + 20; ++at)
            see(history, QStringLiteral("/%1").arg(at));
        int steps = 0;
        while (history.step(-1))
            ++steps;
        expect("the oldest places are forgotten",
               steps == PlaceHistory::kMostPlaces - 1 && here(history) == "/20");
        expect("a change is told once", told == 2);
        history.clear();
        expect("a cleared history goes nowhere", !history.canGoBack() && !history.canGoForward());
    }

    std::printf("%d differ\n", wrong);
    return wrong ? 1 : 0;
}
