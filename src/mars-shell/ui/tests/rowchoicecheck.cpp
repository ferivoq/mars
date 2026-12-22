#include <cstdio>

#include <QCoreApplication>

#include "core/rowmodel.h"
#include "design/rowchoice.h"

namespace {

int wrong = 0;

QVariantList rowsNamed(const QStringList &names)
{
    QVariantList rows;
    for (const QString &name : names)
        rows.append(QVariantMap{{"id", name}, {"name", name}, {"path", "/d/" + name}});
    return rows;
}

void expect(const char *what, const RowChoice &choice, const QStringList &names, int cursor)
{
    QStringList want;
    for (const QString &name : names)
        want.append("/d/" + name);
    if (choice.chosen() == want && choice.cursor() == cursor)
        return;
    ++wrong;
    std::printf("DIFF %s: chose %s at %d\n", what, qPrintable(choice.chosen().join(' ')), choice.cursor());
}

void truth(const char *what, bool holds)
{
    if (holds)
        return;
    ++wrong;
    std::printf("DIFF %s\n", what);
}

}

int main(int argc, char **argv)
{
    QCoreApplication app(argc, argv);
    RowModel rows;
    RowChoice choice;
    const auto list = [&](const QStringList &names) {
        rows.reset(rowsNamed(names));
        choice.setCount(rows.rowCount());
    };
    choice.setMultiple(true);
    choice.setRows(&rows);
    list({"a", "b", "c", "d", "e"});

    choice.step(1, Qt::ShiftModifier);
    choice.step(1, Qt::ShiftModifier);
    expect("Shift and an arrow choose a range before any click", choice, {"a", "b"}, 1);

    choice.clear();
    choice.chooseRow(rows.get(2));
    choice.step(1, Qt::ShiftModifier);
    expect("a range starts at a row a column chose", choice, {"c", "d"}, 3);

    choice.setChosen({"/d/b"});
    choice.step(1, Qt::ShiftModifier);
    expect("a range starts at a row chosen by path", choice, {"b", "c"}, 2);

    choice.choose(1, Qt::NoModifier);
    list({"new", "a", "b", "c", "d", "e"});
    expect("the cursor stays on its row when one arrives above", choice, {"b"}, 2);
    choice.choose(4, Qt::ShiftModifier);
    expect("so does the start of a range", choice, {"b", "c", "d"}, 4);

    choice.choose(0, Qt::NoModifier);
    choice.choose(2, Qt::ControlModifier);
    expect("Ctrl adds a row", choice, {"new", "b"}, 2);
    choice.choose(3, Qt::ShiftModifier);
    expect("and Shift adds a range from it, keeping the row picked before", choice, {"new", "b", "c"}, 3);
    choice.choose(5, Qt::ShiftModifier);
    choice.choose(3, Qt::ShiftModifier);
    expect("a range made smaller lets go of its own rows only", choice, {"new", "b", "c"}, 3);
    choice.choose(0, Qt::ShiftModifier);
    expect("a range over a row picked before holds it once", choice, {"new", "a", "b"}, 0);
    choice.choose(1, Qt::NoModifier);
    choice.choose(2, Qt::ShiftModifier);
    expect("a plain click forgets the rows picked before", choice, {"a", "b"}, 2);

    choice.choose(1, Qt::NoModifier);
    choice.roam(2);
    expect("Ctrl and an arrow move the cursor and choose nothing", choice, {"a"}, 3);
    choice.toggleCursor();
    expect("Ctrl+Space adds the row under the cursor", choice, {"a", "c"}, 3);
    choice.roam(1);
    choice.step(1, Qt::ShiftModifier);
    expect("Shift then reaches from the last row picked", choice, {"a", "c", "d", "e"}, 5);
    choice.choose(3, Qt::NoModifier);
    choice.toggleCursor();
    expect("Ctrl+Space lets go of a chosen row", choice, {}, 3);
    choice.roam(1);
    if (!choice.roaming()) {
        ++wrong;
        std::printf("DIFF a cursor moved on its own is not marked\n");
    }
    choice.step(1, Qt::NoModifier);
    if (choice.roaming()) {
        ++wrong;
        std::printf("DIFF the mark outlives the next plain choice\n");
    }

    list({"a", "b", "c", "d", "e"});
    choice.choose(0, Qt::NoModifier);
    choice.roam(1);
    choice.beginBox(Qt::NoModifier);
    choice.stretchBox(QRectF(0, 1, 1, 3), 1, true, true);
    expect("a box replaces the choice", choice, {"b", "c", "d"}, 3);
    truth("a box leaves no lone cursor behind", !choice.roaming());
    choice.stretchBox(QRectF(0, 1, 1, 2), 1, true, true);
    expect("and lets go of the rows it leaves", choice, {"b", "c"}, 2);
    int changes = 0;
    const auto counting = QObject::connect(&choice, &RowChoice::chosenChanged, &choice, [&changes] { ++changes; });
    choice.stretchBox(QRectF(0, 1, 1, 2), 1, true, true);
    truth("a move within the same rows changes nothing", changes == 0);
    choice.stretchBox(QRectF(0, 0, 1, 5), 1, true, true);
    truth("a move over many rows is one change", changes == 1);
    QObject::disconnect(counting);
    choice.stretchBox(QRectF(0, 1, 1, 2), 1, true, true);
    choice.endBox();
    truth("the rows of the choice follow when the box is let go", choice.chosenRows().size() == 2);
    choice.choose(3, Qt::ShiftModifier);
    expect("Shift then reaches from where the box began", choice, {"b", "c", "d"}, 3);

    choice.beginBox(Qt::NoModifier);
    choice.stretchBox(QRectF(0, 5, 1, 0), 1, true, false);
    expect("a box over nothing chooses nothing", choice, {}, 3);
    choice.stretchBox(QRectF(0, 3, 1, 4), 1, true, false);
    expect("a box drawn upward from below the rows ends at its top row", choice, {"d", "e"}, 3);
    choice.cancelBox();
    expect("Escape brings the choice from before back", choice, {"b", "c", "d"}, 3);
    choice.stretchBox(QRectF(0, 0, 1, 1), 1, true, true);
    expect("and the rest of the drag does nothing", choice, {"b", "c", "d"}, 3);

    choice.setChosen({"/d/a", "/d/c"});
    choice.beginBox(Qt::ShiftModifier);
    choice.stretchBox(QRectF(0, 2, 1, 2), 1, true, true);
    expect("Shift adds the box to the choice", choice, {"a", "c", "d"}, 3);
    choice.stretchBox(QRectF(0, 3, 1, 1), 1, true, true);
    expect("and a box leaving a row chosen before keeps it", choice, {"a", "c", "d"}, 3);
    choice.endBox();

    choice.setChosen({"/d/a", "/d/c"});
    choice.beginBox(Qt::ControlModifier);
    choice.stretchBox(QRectF(0, 1, 1, 3), 1, true, true);
    expect("Ctrl turns every row in the box around", choice, {"a", "b", "d"}, 3);
    choice.stretchBox(QRectF(0, 1, 1, 1), 1, true, true);
    expect("against the choice at the start", choice, {"a", "c", "b"}, 1);
    choice.endBox();
    choice.choose(3, Qt::ShiftModifier);
    expect("a range after it keeps what was chosen outside", choice, {"a", "b", "c", "d"}, 3);

    choice.beginBox(Qt::NoModifier);
    choice.stretchBox(QRectF(1, 0, 1, 2), 3, false, true);
    expect("a box over a grid takes its cells only", choice, {"b", "e"}, 4);
    choice.stretchBox(QRectF(1, 0, 2, 2), 3, true, true);
    expect("a corner past the last cell ends at the one above it", choice, {"b", "c", "e"}, 2);
    choice.stretchBox(QRectF(2, 1, 1, 1), 3, true, true);
    expect("the empty end of the last line is nothing", choice, {}, 3);
    choice.stretchBox(QRectF(-1, -1, 9, 9), 3, true, true);
    expect("a box past every edge takes everything once", choice, {"a", "b", "c", "d", "e"}, 2);
    list({"new", "a", "b", "c", "d", "e"});
    choice.stretchBox(QRectF(-1, -1, 9, 9), 3, true, true);
    expect("a row that arrives under a box is taken at its next move", choice, {"new", "a", "b", "c", "d", "e"}, 5);
    choice.setChosen({"/d/a"});
    choice.stretchBox(QRectF(0, 0, 1, 1), 1, true, true);
    expect("a choice made from elsewhere ends the box", choice, {"a"}, 1);

    list({"a", "b", "c", "d", "e"});
    choice.choose(1, Qt::NoModifier);
    choice.choose(3, Qt::ControlModifier);
    choice.replace("/d/b", "/d/z");
    expect("a renamed row stays chosen while its old row is on show", choice, {"z", "d"}, 3);
    truth("under its new name", choice.chosenRows().at(0).toMap().value("name") == "z");
    list({"a", "c", "d", "e", "z"});
    expect("and once its new one is", choice, {"z", "d"}, 2);
    choice.replace("/d/a", "/d/y");
    expect("renaming a row that isn't chosen changes nothing", choice, {"z", "d"}, 2);
    choice.replace("/d/y", "/d/a");
    choice.setChosen({"/d/gone", "/d/d"});
    expect("a path without a row isn't chosen", choice, {"d"}, 2);
    choice.choose(0, Qt::ControlModifier);
    list({"a", "c", "d", "e", "gone"});
    expect("nor comes back once the user chose something else", choice, {"d", "a"}, 0);
    choice.setChosen({"/other/a"});
    expect("a file of the same name in another folder is another file", choice, {}, -1);
    choice.setChosen({"/d/d"});
    choice.beginBox(Qt::ShiftModifier);
    choice.letGo({"/d/d"});
    choice.stretchBox(QRectF(0, 0, 1, 1), 1, true, true);
    expect("files that went leave a running box, which goes on", choice, {"a"}, 0);
    choice.endBox();
    list({"a", "b", "c", "d", "e"});
    choice.setChosen({"/d/d"});
    choice.letGo({"/d/a", "/d/d"});
    expect("rows that went leave the choice", choice, {}, 3);
    choice.choose(0, Qt::NoModifier);
    truth("a click is no step", !choice.madeByStep());
    choice.step(1, Qt::NoModifier);
    truth("a key press is", choice.madeByStep());
    choice.setChosen({"/d/c"});
    truth("until the choice is made another way", !choice.madeByStep());

    QStringList many;
    for (int at = 0; at < 10000; ++at)
        many.append(QStringLiteral("file %1").arg(at));
    list(many);
    choice.beginBox(Qt::NoModifier);
    choice.stretchBox(QRectF(0, 0, 1, 10000), 1, true, true);
    choice.endBox();
    truth("a box reaches rows no view has made", choice.chosen().size() == 10000 && choice.cursor() == 9999);
    list({"new", "a", "b", "c", "d", "e"});

    choice.choose(2, Qt::NoModifier);
    choice.setHolding(true);
    QCoreApplication::processEvents();
    list({});
    if (choice.chosenRows().size() != 1) {
        ++wrong;
        std::printf("DIFF a chosen row is forgotten while its folder is read again\n");
    }
    choice.setHolding(false);
    QCoreApplication::processEvents();
    truth("a row that is gone isn't chosen", choice.chosenRows().isEmpty());

    const auto change = [&](const QVariantList &ops) {
        truth("the changes fit", rows.apply(ops));
        choice.setCount(rows.rowCount());
    };
    const auto inserted = [](int at, const QString &name) {
        return QVariantMap{{"op", "insert"}, {"at", at}, {"rows", rowsNamed({name})}};
    };
    const auto removed = [](int at) { return QVariantMap{{"op", "remove"}, {"at", at}}; };

    list({"a", "b", "c"});
    choice.chooseRow(rows.get(1));
    list({"a", "c"});
    expect("a row a column chose leaves the choice once it was listed and went", choice, {}, 1);
    choice.chooseRow(rowsNamed({"far"}).at(0).toMap());
    expect("one that was never listed stays", choice, {"far"}, -1);
    choice.letGoUnlisted();
    expect("until the list is known to lack it", choice, {}, -1);

    list({"a", "b", "c"});
    choice.choose(1, Qt::NoModifier);
    choice.replace("/d/b", "/d/x");
    choice.replace("/d/x", "/d/y");
    expect("a row renamed twice before the list knows stays chosen", choice, {"y"}, 1);
    int seen = 0;
    const auto watching = QObject::connect(&choice, &RowChoice::chosenChanged, &choice, [&seen] { ++seen; });
    change({removed(1), inserted(2, "y")});
    expect("and moves to its new place", choice, {"y"}, 2);
    truth("without being let go in between", seen == 0);
    choice.replace("/d/y", "/d/.y");
    change({removed(2)});
    expect("a row renamed to a hidden name leaves the choice with its old row", choice, {}, 2);
    change({inserted(2, "y")});
    expect("and a new file under the old name doesn't bring it back", choice, {}, 2);

    list({"a", "b", "c"});
    choice.choose(1, Qt::NoModifier);
    choice.replace("/d/b", "/d/.b");
    QVariantMap anotherB = rowsNamed({"b"}).at(0).toMap();
    anotherB.insert("size", 7);
    rows.reset({rowsNamed({"a"}).at(0), anotherB, rowsNamed({"c"}).at(0)});
    expect("nor one that took the name before the list told", choice, {}, 1);
    truth("nor is it lit", !choice.has("/d/b"));

    list({"a", "b", "c"});
    choice.choose(1, Qt::NoModifier);
    choice.replace("/d/b", "/d/bb");
    truth("a renamed row stays lit", choice.has("/d/b"));
    choice.step(1, Qt::ShiftModifier);
    expect("Shift reaches from a row just renamed", choice, {"bb", "c"}, 2);
    choice.choose(0, Qt::NoModifier);
    choice.choose(1, Qt::NoModifier);
    expect("a click on it chooses the file it is now", choice, {"bb"}, 1);
    choice.chooseRow(rows.get(1));
    expect("from a column too", choice, {"bb"}, 1);
    choice.chooseAll();
    change({removed(1), inserted(1, "bb")});
    expect("and Ctrl+A keeps it", choice, {"a", "bb", "c"}, 1);
    choice.choose(1, Qt::NoModifier);
    choice.replace("/d/bb", "/d/x");
    choice.replace("/d/x", "/d/bb");
    expect("a name changed there and back is itself", choice, {"bb"}, 1);
    list({"a", "y"});

    choice.choose(0, Qt::NoModifier);
    seen = 0;
    change({inserted(0, "new"), QVariantMap{{"op", "move"}, {"from", 1}, {"to", 2}}});
    expect("a chosen row that moves stays chosen under the cursor", choice, {"a"}, 2);
    truth("and says nothing new", seen == 0);
    QObject::disconnect(watching);

    list({"a", "b", "c", "d"});
    choice.choose(1, Qt::NoModifier);
    choice.beginBox(Qt::NoModifier);
    choice.stretchBox(QRectF(0, 2, 1, 1), 1, true, true);
    choice.replace("/d/b", "/d/bb");
    change({removed(1), inserted(1, "bb")});
    choice.cancelBox();
    expect("Escape brings back a row renamed while the box was drawn", choice, {"bb"}, 1);

    choice.beginBox(Qt::NoModifier);
    choice.stretchBox(QRectF(0, 2, 1, 2), 1, true, true);
    change({removed(3)});
    choice.endBox();
    expect("a row that goes under a box isn't chosen when it ends", choice, {"c"}, 3);

    RowModel reordered;
    choice.choose(0, Qt::NoModifier);
    seen = 0;
    const auto swapping = QObject::connect(&choice, &RowChoice::chosenChanged, &choice, [&seen] { ++seen; });
    choice.setRows(&reordered);
    choice.setHolding(true);
    QCoreApplication::processEvents();
    reordered.reset(rowsNamed({"c", "bb", "a"}));
    choice.setCount(3);
    choice.setHolding(false);
    QCoreApplication::processEvents();
    expect("a new order keeps the choice", choice, {"a"}, 2);
    truth("without letting it go in between", seen == 0);
    QObject::disconnect(swapping);
    choice.setRows(&rows);

    choice.setHolding(true);
    choice.setChosen({"/d/a", "/d/c"});
    list({"a", "b", "c"});
    choice.setHolding(false);
    QCoreApplication::processEvents();
    expect("files chosen before their rows arrive leave the cursor on the last", choice, {"a", "c"}, 2);
    choice.step(1, Qt::NoModifier);
    choice.chooseAll();
    truth("choosing everything is no step", !choice.madeByStep());

    const QString mark(1, QChar(u'\0'));
    const auto odd = [&mark](const QString &id, const QString &path) {
        return QVariantMap{{"id", id}, {"name", id}, {"path", mark + path}};
    };
    rows.reset({odd(mark + "bad%FF", "/d/bad%FF"), odd("50%.txt", "/%FE/50%25.txt")});
    choice.setCount(2);
    choice.choose(0, Qt::NoModifier);
    truth("a name that isn't text can be chosen", choice.chosen() == QStringList{mark + "/d/bad%FF"});
    choice.choose(1, Qt::NoModifier);
    truth("so can one with a % in a folder that isn't", choice.chosen() == QStringList{mark + "/%FE/50%25.txt"});

    list(many);
    choice.chooseAll();
    QVariantList arrivals;
    for (int at = 0; at < 256; ++at)
        arrivals.append(inserted(0, QStringLiteral("late %1").arg(at)));
    change(arrivals);
    truth("rows arriving over a big choice leave it as it was", choice.chosen().size() == 10000);

    choice.setMultiple(false);
    list({"a", "b", "c"});
    choice.choose(0, Qt::NoModifier);
    choice.step(1, Qt::ShiftModifier);
    expect("a single choice never grows", choice, {"b"}, 1);
    choice.beginBox(Qt::NoModifier);
    choice.stretchBox(QRectF(0, 0, 1, 3), 1, true, true);
    expect("and takes no box", choice, {"b"}, 1);

    std::printf("%d differ\n", wrong);
    return wrong ? 1 : 0;
}
