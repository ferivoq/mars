#include <cstdio>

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

}

int main()
{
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

    choice.choose(2, Qt::NoModifier);
    choice.setHolding(true);
    list({});
    if (choice.chosenRows().size() != 1) {
        ++wrong;
        std::printf("DIFF a chosen row is forgotten while its folder is read again\n");
    }
    choice.setHolding(false);
    if (!choice.chosenRows().isEmpty()) {
        ++wrong;
        std::printf("DIFF a row that is gone is still chosen\n");
    }

    choice.setMultiple(false);
    list({"a", "b", "c"});
    choice.choose(0, Qt::NoModifier);
    choice.step(1, Qt::ShiftModifier);
    expect("a single choice never grows", choice, {"b"}, 1);

    std::printf("%d differ\n", wrong);
    return wrong ? 1 : 0;
}
