#include "rowchoice.h"

#include <algorithm>
#include <iterator>
#include <utility>

namespace {

const QString kPath = QStringLiteral("path");
const QString kName = QStringLiteral("name");
const QString kEscapedPercent = QStringLiteral("%25");
constexpr QChar kBytesMark = u'\0';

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
    if (m_rows)
        disconnect(m_rows, nullptr, this, nullptr);
    m_box.reset();
    m_rows = rows;
    if (rows)
        connect(rows, &RowModel::settled, this, &RowChoice::refreshRows);
    Q_EMIT rowsChanged();
    refreshSoon();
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
    refreshSoon();
}

void RowChoice::setHolding(bool holding)
{
    if (holding == m_holding)
        return;
    m_holding = holding;
    Q_EMIT holdingChanged();
    refreshSoon();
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
    dropBox();
    m_madeByStep = false;
    setRoaming(false);
    want(chosen);
    m_anchorPath = chosen.isEmpty() ? QString() : chosen.constLast();
    m_pickedBefore = chosen;
    m_pickedBefore.removeAll(m_anchorPath);
    if (!chosen.isEmpty())
        moveCursor(chosen.constLast(), indexOf(chosen.constLast()));
}

void RowChoice::want(const QStringList &paths)
{
    m_wanted = paths;
    m_wantedSet = QSet<QString>(paths.cbegin(), paths.cend());
    if (m_box)
        showChosen(paths, m_chosenRows);
    else
        refreshRows();
}

void RowChoice::showChosen(const QStringList &paths, const QVariantList &rows)
{
    const bool pathsChanged = paths != m_chosen;
    const bool rowsChanged = rows != m_chosenRows;
    if (pathsChanged) {
        m_chosen = paths;
        m_chosenSet = QSet<QString>(paths.cbegin(), paths.cend());
    }
    m_chosenRows = rows;
    if (pathsChanged)
        Q_EMIT chosenChanged();
    if (rowsChanged)
        Q_EMIT chosenRowsChanged();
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

int RowChoice::listedAt(const QString &path) const
{
    if (!m_rows || path.isEmpty())
        return -1;
    const int index = m_rows->indexOf(idOf(path));
    return index >= 0 && m_rows->get(index).value(kPath).toString() == path ? index : -1;
}

int RowChoice::indexOf(const QString &path) const
{
    if (m_renamed.contains(path))
        return -1;
    const int index = listedAt(path);
    if (index >= 0)
        return index;
    for (auto it = m_renamed.cbegin(); it != m_renamed.cend(); ++it)
        if (it->path == path)
            return listedAt(it.key());
    return -1;
}

QString RowChoice::idOf(const QString &path) const
{
    if (m_keyedByPath)
        return path;
    QString name = path.sliced(path.lastIndexOf(u'/') + 1);
    if (!path.startsWith(kBytesMark) || name.startsWith(kBytesMark))
        return name;
    if (name.count(u'%') > name.count(kEscapedPercent))
        return kBytesMark + name;
    return name.replace(kEscapedPercent, QStringLiteral("%"));
}

QString RowChoice::currentPath(const QString &path) const
{
    const auto renamed = m_renamed.constFind(path);
    return renamed == m_renamed.cend() ? path : renamed->path;
}

QVariantMap RowChoice::underCurrentName(QVariantMap row) const
{
    const auto renamed = m_renamed.constFind(row.value(kPath).toString());
    if (renamed == m_renamed.cend())
        return row;
    row.insert(kPath, renamed->path);
    row.insert(kName, renamed->path.sliced(renamed->path.lastIndexOf(u'/') + 1));
    return row;
}

QVariantMap RowChoice::rowAt(int index) const
{
    return m_rows && index >= 0 && index < m_count ? underCurrentName(m_rows->get(index))
                                                   : QVariantMap();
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
    dropBox();
    m_madeByStep = false;
    const QString path = pathAt(index);
    if (path.isEmpty())
        return;
    const bool extending = m_multiple && (modifiers & Qt::ShiftModifier);
    const int anchor = extending ? indexOf(m_anchorPath) : -1;
    if (anchor >= 0)
        want(withPicked(range(anchor, index)));
    else if (m_multiple && (modifiers & Qt::ControlModifier))
        want(flipped(path));
    else
        want({path});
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
        if (has(path) && !inRange.contains(path))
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
    m_madeByStep = true;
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
    dropBox();
    if (!m_multiple)
        return;
    m_madeByStep = false;
    want(range(0, m_count - 1));
}

void RowChoice::chooseRow(const QVariantMap &listedRow)
{
    const QVariantMap row = underCurrentName(listedRow);
    const QString path = row.value(kPath).toString();
    if (path.isEmpty())
        return;
    dropBox();
    m_outside.insert(path, row);
    setChosen({path});
}

void RowChoice::replace(const QString &path, const QString &replacement)
{
    const auto renamed = [&](QStringList paths) {
        std::replace(paths.begin(), paths.end(), path, replacement);
        return paths;
    };
    if (m_box) {
        m_box->chosenBefore = renamed(m_box->chosenBefore);
        m_box->chosenBeforeSet =
            QSet<QString>(m_box->chosenBefore.cbegin(), m_box->chosenBefore.cend());
        if (m_box->cursorPathBefore == path)
            m_box->cursorPathBefore = replacement;
        if (m_box->startPath == path)
            m_box->startPath = replacement;
    }
    m_pickedBefore = renamed(m_pickedBefore);
    if (m_anchorPath == path)
        m_anchorPath = replacement;
    if (m_cursorPath == path)
        m_cursorPath = replacement;
    const auto earlier = std::find_if(m_renamed.cbegin(), m_renamed.cend(),
                                      [&path](const Renamed &entry) { return entry.path == path; });
    const QString listedPath = earlier == m_renamed.cend() ? path : earlier.key();
    m_renamed.remove(listedPath);
    if (const int index = listedAt(listedPath); index >= 0 && listedPath != replacement)
        m_renamed.insert(listedPath, {.path = replacement, .oldRow = m_rows->get(index)});
    want(renamed(m_wanted));
}

void RowChoice::letGo(const QStringList &paths)
{
    const QSet<QString> gone(paths.cbegin(), paths.cend());
    const auto isGone = [&gone](const QString &path) { return gone.contains(path); };
    if (m_box) {
        m_box->chosenBefore.removeIf(isGone);
        m_box->chosenBeforeSet -= gone;
    }
    if (std::none_of(m_wanted.cbegin(), m_wanted.cend(), isGone))
        return;
    m_pickedBefore.removeIf(isGone);
    if (isGone(m_anchorPath))
        m_anchorPath.clear();
    QStringList kept = m_wanted;
    kept.removeIf(isGone);
    want(kept);
}

void RowChoice::letGoUnlisted()
{
    m_outside.clear();
    QStringList listed = m_wanted;
    listed.removeIf([this](const QString &path) { return indexOf(path) < 0; });
    want(listed);
}

void RowChoice::clear()
{
    setChosen({});
    moveCursor({}, -1);
}

void RowChoice::beginBox(int modifiers)
{
    if (!m_multiple || m_box)
        return;
    m_box = Box{
        .kind = modifiers & Qt::ShiftModifier     ? BoxKind::Adding
                : modifiers & Qt::ControlModifier ? BoxKind::Toggling
                                                  : BoxKind::Replacing,
        .chosenBefore = m_chosen,
        .chosenBeforeSet = m_chosenSet,
        .cursorPathBefore = m_cursorPath,
        .cursorBefore = m_cursor,
        .roamingBefore = m_roaming,
        .touched = std::nullopt,
        .startPath = QString(),
    };
    setRoaming(false);
}

void RowChoice::stretchBox(const QRectF &cells, int across, bool rightward, bool downward)
{
    if (!m_box || across < 1)
        return;
    const QRect touched = touchedCells(cells.toRect(), across);
    if (m_box->touched != touched) {
        want(boxed(pathsIn(touched, across)));
        if (!m_box)
            return;
        m_box->touched = touched;
    }
    if (touched.isEmpty()) {
        m_box->startPath.clear();
        moveCursor(m_box->cursorPathBefore, m_box->cursorBefore);
        return;
    }
    m_box->startPath = pathAt(cornerOf(touched, across, !rightward, !downward));
    const int end = cornerOf(touched, across, rightward, downward);
    moveCursor(pathAt(end), end);
}

void RowChoice::endBox()
{
    if (!m_box)
        return;
    const Box box = *std::exchange(m_box, std::nullopt);
    m_madeByStep = false;
    if (box.kind == BoxKind::Replacing || !box.startPath.isEmpty()) {
        m_anchorPath = box.startPath;
        m_pickedBefore.clear();
        if (box.kind != BoxKind::Replacing)
            std::copy_if(box.chosenBefore.cbegin(), box.chosenBefore.cend(),
                         std::back_inserter(m_pickedBefore),
                         [this](const QString &path) { return has(path) && path != m_anchorPath; });
    }
    refreshRows();
}

void RowChoice::cancelBox()
{
    if (!m_box)
        return;
    const Box box = *std::exchange(m_box, std::nullopt);
    setRoaming(box.roamingBefore);
    want(box.chosenBefore);
    moveCursor(box.cursorPathBefore, box.cursorBefore);
    refreshRows();
}

void RowChoice::dropBox()
{
    if (!m_box)
        return;
    m_box.reset();
    refreshRows();
}

QRect RowChoice::touchedCells(const QRect &cells, int across) const
{
    if (cells.width() < 1 || cells.height() < 1 || m_count < 1)
        return {};
    const QRect touched = cells.intersected(QRect(0, 0, across, (m_count + across - 1) / across));
    return touched.isEmpty() || touched.top() * across + touched.left() >= m_count ? QRect()
                                                                                   : touched;
}

QStringList RowChoice::pathsIn(const QRect &cells, int across) const
{
    QStringList paths;
    for (int line = cells.top(); line <= cells.bottom(); ++line)
        for (int at = line * across + cells.left();
             at <= std::min(line * across + cells.right(), m_count - 1); ++at)
            if (const QString path = pathAt(at); !path.isEmpty())
                paths.append(path);
    return paths;
}

int RowChoice::cornerOf(const QRect &cells, int across, bool right, bool bottom) const
{
    const int at =
        (bottom ? cells.bottom() : cells.top()) * across + (right ? cells.right() : cells.left());
    if (at < m_count)
        return at;
    return cells.height() > 1 ? at - across : m_count - 1;
}

QStringList RowChoice::boxed(const QStringList &paths) const
{
    if (m_box->kind == BoxKind::Replacing)
        return paths;
    QStringList out = m_box->chosenBefore;
    if (m_box->kind == BoxKind::Toggling) {
        const QSet<QString> inBox(paths.cbegin(), paths.cend());
        out.removeIf([&inBox](const QString &path) { return inBox.contains(path); });
    }
    for (const QString &path : paths)
        if (!m_box->chosenBeforeSet.contains(path))
            out.append(path);
    return out;
}

void RowChoice::refreshSoon()
{
    if (std::exchange(m_refreshDue, true))
        return;
    QMetaObject::invokeMethod(
        this,
        [this] {
            m_refreshDue = false;
            refreshRows();
        },
        Qt::QueuedConnection);
}

void RowChoice::forgetOldNames()
{
    m_renamed.removeIf([this](const auto &entry) {
        const int index = listedAt(entry.key());
        return index < 0 || m_rows->get(index) != entry->oldRow || listedAt(entry->path) >= 0;
    });
}

void RowChoice::refreshRows()
{
    forgetOldNames();
    followCursor();
    if (m_box) {
        m_box->touched.reset();
        return;
    }
    m_outside.removeIf([this](const auto &entry) { return !m_wantedSet.contains(entry.key()); });
    QHash<QString, QVariantMap> held;
    if (m_holding)
        for (const QVariant &row : std::as_const(m_chosenRows))
            held.insert(row.toMap().value(kPath).toString(), row.toMap());
    QVariantList rows;
    QStringList listed;
    for (const QString &path : std::as_const(m_wanted)) {
        const int index = indexOf(path);
        const QVariantMap row = index >= 0 ? underCurrentName(m_rows->get(index))
                                           : m_outside.value(path, held.value(path));
        if (index >= 0)
            m_outside.remove(path);
        if (row.contains(kPath)) {
            rows.append(row);
            listed.append(path);
        }
    }
    showChosen(listed, rows);
}
