#include "rowchoice.h"

#include <algorithm>

namespace {

const QString kPath = QStringLiteral("path");
const QString kName = QStringLiteral("name");

}

RowChoice::RowChoice(QObject *parent) : QObject(parent)
{
    m_typed.setSingleShot(true);
    connect(&m_typed, &QTimer::timeout, this, [this] { m_typedText.clear(); });
}

void RowChoice::setRows(RowModel *rows)
{
    if (rows == m_rows)
        return;
    for (const QMetaObject::Connection &watch : std::as_const(m_watches))
        disconnect(watch);
    m_watches.clear();
    m_rows = rows;
    if (rows) {
        const auto refresh = [this] { refreshRows(); };
        m_watches = {
            connect(rows, &QAbstractItemModel::rowsInserted, this, refresh),
            connect(rows, &QAbstractItemModel::rowsRemoved, this, refresh),
            connect(rows, &QAbstractItemModel::dataChanged, this, refresh),
            connect(rows, &QAbstractItemModel::modelReset, this, refresh),
        };
    }
    Q_EMIT rowsChanged();
    refreshRows();
}

void RowChoice::setCount(int count)
{
    if (count == m_count)
        return;
    m_count = count;
    Q_EMIT countChanged();
}

void RowChoice::setMultiple(bool multiple)
{
    if (multiple == m_multiple)
        return;
    m_multiple = multiple;
    Q_EMIT multipleChanged();
}

void RowChoice::setKeyedByPath(bool byPath)
{
    if (byPath == m_keyedByPath)
        return;
    m_keyedByPath = byPath;
    Q_EMIT keyedByPathChanged();
    refreshRows();
}

void RowChoice::setHolding(bool holding)
{
    if (holding == m_holding)
        return;
    m_holding = holding;
    Q_EMIT holdingChanged();
    refreshRows();
}

void RowChoice::setTypeAheadMs(int ms)
{
    if (ms == m_typed.interval())
        return;
    m_typed.setInterval(ms);
    Q_EMIT typeAheadMsChanged();
}

void RowChoice::setChosen(const QStringList &chosen)
{
    setRoaming(false);
    changeChosen(chosen);
    m_anchorPath = chosen.isEmpty() ? QString() : chosen.constLast();
    m_pickedBefore = chosenBesides(m_anchorPath);
    if (!chosen.isEmpty())
        moveCursor(chosen.constLast(), indexOf(chosen.constLast()));
}

void RowChoice::changeChosen(const QStringList &chosen)
{
    if (chosen == m_chosen)
        return;
    m_chosen = chosen;
    m_chosenSet = QSet<QString>(chosen.cbegin(), chosen.cend());
    for (auto it = m_outside.begin(); it != m_outside.end();)
        it = has(it.key()) ? std::next(it) : m_outside.erase(it);
    Q_EMIT chosenChanged();
    refreshRows();
}

void RowChoice::setCursor(int cursor)
{
    if (cursor == m_cursor)
        return;
    moveCursor(pathAt(cursor), cursor);
}

void RowChoice::moveCursor(const QString &path, int index)
{
    m_cursorPath = path;
    if (index == m_cursor)
        return;
    m_cursor = index;
    Q_EMIT cursorChanged();
}

void RowChoice::setRoaming(bool roaming)
{
    if (roaming == m_roaming)
        return;
    m_roaming = roaming;
    Q_EMIT roamingChanged();
}

void RowChoice::followCursor()
{
    if (m_cursorPath.isEmpty())
        return;
    const int index = indexOf(m_cursorPath);
    if (index >= 0)
        moveCursor(m_cursorPath, index);
}

int RowChoice::indexOf(const QString &path) const
{
    return m_rows && !path.isEmpty() ? m_rows->indexOf(idOf(path)) : -1;
}

QString RowChoice::idOf(const QString &path) const
{
    return m_keyedByPath ? path : path.sliced(path.lastIndexOf(u'/') + 1);
}

QVariantMap RowChoice::rowAt(int index) const
{
    return m_rows && index >= 0 && index < m_count ? m_rows->get(index) : QVariantMap();
}

QString RowChoice::pathAt(int index) const
{
    return rowAt(index).value(kPath).toString();
}

void RowChoice::choose(int index, int modifiers)
{
    setRoaming(false);
    pick(index, modifiers);
}

void RowChoice::pick(int index, int modifiers)
{
    const QString path = pathAt(index);
    if (path.isEmpty())
        return;
    const bool extending = m_multiple && (modifiers & Qt::ShiftModifier);
    const int anchor = extending ? indexOf(m_anchorPath) : -1;
    if (anchor >= 0)
        changeChosen(withPicked(range(anchor, index)));
    else if (m_multiple && (modifiers & Qt::ControlModifier))
        changeChosen(flipped(path));
    else
        changeChosen({path});
    if (anchor < 0) {
        m_anchorPath = path;
        m_pickedBefore = chosenBesides(path);
    }
    moveCursor(path, index);
}

QStringList RowChoice::flipped(const QString &path) const
{
    QStringList out = m_chosen;
    if (out.removeAll(path) == 0)
        out.append(path);
    return out;
}

QStringList RowChoice::chosenBesides(const QString &path) const
{
    QStringList others = m_chosen;
    others.removeAll(path);
    return others;
}

QStringList RowChoice::withPicked(const QStringList &paths) const
{
    const QSet<QString> inRange(paths.cbegin(), paths.cend());
    QStringList out;
    for (const QString &path : m_pickedBefore)
        if (!inRange.contains(path))
            out.append(path);
    return out + paths;
}

void RowChoice::toggle(int index)
{
    choose(index, m_multiple ? Qt::ControlModifier : Qt::NoModifier);
}

void RowChoice::toggleCursor()
{
    pick(m_cursor, Qt::ControlModifier);
}

int RowChoice::stepped(int by) const
{
    return m_count == 0 ? -1 : std::clamp(m_cursor + by, 0, m_count - 1);
}

int RowChoice::step(int by, int modifiers)
{
    const int next = stepped(by);
    choose(next, modifiers & Qt::ShiftModifier);
    return next;
}

int RowChoice::roam(int by)
{
    const int next = stepped(by);
    setCursor(next);
    setRoaming(next >= 0);
    return next;
}

int RowChoice::typeAhead(const QString &letter)
{
    m_typedText += letter.toLower();
    m_typed.start();
    for (int at = 0; at < m_count; ++at) {
        if (rowAt(at).value(kName).toString().toLower().startsWith(m_typedText)) {
            choose(at, Qt::NoModifier);
            return at;
        }
    }
    return -1;
}

QStringList RowChoice::range(int from, int to) const
{
    QStringList paths;
    for (int at = std::min(from, to); at <= std::max(from, to); ++at)
        if (const QString path = pathAt(at); !path.isEmpty())
            paths.append(path);
    return paths;
}

void RowChoice::chooseAll()
{
    if (m_multiple)
        changeChosen(range(0, m_count - 1));
}

void RowChoice::chooseRow(const QVariantMap &row)
{
    const QString path = row.value(kPath).toString();
    if (path.isEmpty())
        return;
    m_outside.insert(path, row);
    setChosen({path});
}

void RowChoice::clear()
{
    setChosen({});
    moveCursor({}, -1);
}

void RowChoice::refreshRows()
{
    followCursor();
    QHash<QString, QVariantMap> held;
    if (m_holding)
        for (const QVariant &row : std::as_const(m_chosenRows))
            held.insert(row.toMap().value(kPath).toString(), row.toMap());
    QVariantList rows;
    for (const QString &path : std::as_const(m_chosen)) {
        const int index = indexOf(path);
        const QVariantMap row = index >= 0 ? m_rows->get(index) : m_outside.value(path, held.value(path));
        if (row.contains(kPath))
            rows.append(row);
    }
    if (rows == m_chosenRows)
        return;
    m_chosenRows = rows;
    Q_EMIT chosenRowsChanged();
}
