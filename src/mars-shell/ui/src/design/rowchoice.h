#pragma once

#include <QHash>
#include <QObject>
#include <QPointer>
#include <QRect>
#include <QSet>
#include <QStringList>
#include <QTimer>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

#include <optional>

#include "client.h"

class RowChoice : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(RowModel *rows READ rows WRITE setRows NOTIFY rowsChanged)
    Q_PROPERTY(int count READ count WRITE setCount NOTIFY countChanged)
    Q_PROPERTY(bool multiple READ multiple WRITE setMultiple NOTIFY multipleChanged)
    Q_PROPERTY(bool keyedByPath READ keyedByPath WRITE setKeyedByPath NOTIFY keyedByPathChanged)
    Q_PROPERTY(bool holding READ holding WRITE setHolding NOTIFY holdingChanged)
    Q_PROPERTY(int typeAheadMs READ typeAheadMs WRITE setTypeAheadMs NOTIFY typeAheadMsChanged)
    Q_PROPERTY(QStringList chosen READ chosen WRITE setChosen NOTIFY chosenChanged)
    Q_PROPERTY(QVariantList chosenRows READ chosenRows NOTIFY chosenRowsChanged)
    Q_PROPERTY(int cursor READ cursor WRITE setCursor NOTIFY cursorChanged)
    Q_PROPERTY(bool roaming READ roaming NOTIFY roamingChanged)
public:
    explicit RowChoice(QObject *parent = nullptr);

    RowModel *rows() const { return m_rows.data(); }
    void setRows(RowModel *rows);
    int count() const { return m_count; }
    void setCount(int count);
    bool multiple() const { return m_multiple; }
    void setMultiple(bool multiple);
    bool keyedByPath() const { return m_keyedByPath; }
    void setKeyedByPath(bool byPath);
    bool holding() const { return m_holding; }
    void setHolding(bool holding);
    int typeAheadMs() const { return m_typed.interval(); }
    void setTypeAheadMs(int ms);
    QStringList chosen() const { return m_chosen; }
    void setChosen(const QStringList &chosen);
    QVariantList chosenRows() const { return m_chosenRows; }
    int cursor() const { return m_cursor; }
    void setCursor(int cursor);
    bool roaming() const { return m_roaming; }

    Q_INVOKABLE QString idOf(const QString &path) const;
    Q_INVOKABLE bool has(const QString &path) const
    {
        return m_chosenSet.contains(currentPath(path));
    }
    Q_INVOKABLE bool wants(const QString &path) const { return m_wantedSet.contains(path); }
    Q_INVOKABLE void choose(int index, int modifiers);
    Q_INVOKABLE void toggle(int index);
    Q_INVOKABLE int step(int by, int modifiers);
    Q_INVOKABLE int roam(int by);
    Q_INVOKABLE void toggleCursor();
    Q_INVOKABLE int typeAhead(const QString &letter);
    Q_INVOKABLE void chooseAll();
    Q_INVOKABLE void chooseRow(const QVariantMap &listedRow);
    Q_INVOKABLE void replace(const QString &path, const QString &replacement);
    Q_INVOKABLE void letGo(const QStringList &paths);
    Q_INVOKABLE void letGoUnlisted();
    Q_INVOKABLE bool madeByStep() const { return m_madeByStep; }
    Q_INVOKABLE void clear();
    Q_INVOKABLE void beginBox(int modifiers);
    Q_INVOKABLE void stretchBox(const QRectF &cells, int across, bool rightward, bool downward);
    Q_INVOKABLE void endBox();
    Q_INVOKABLE void cancelBox();

Q_SIGNALS:
    void rowsChanged();
    void countChanged();
    void multipleChanged();
    void keyedByPathChanged();
    void holdingChanged();
    void typeAheadMsChanged();
    void chosenChanged();
    void chosenRowsChanged();
    void cursorChanged();
    void roamingChanged();

private:
    enum class BoxKind { Replacing, Adding, Toggling };
    struct Box
    {
        BoxKind kind;
        QStringList chosenBefore;
        QSet<QString> chosenBeforeSet;
        QString cursorPathBefore;
        int cursorBefore;
        bool roamingBefore;
        std::optional<QRect> touched;
        QString startPath;
    };

    struct Renamed
    {
        QString path;
        QVariantMap oldRow;
    };

    QString currentPath(const QString &path) const;
    QVariantMap underCurrentName(QVariantMap row) const;
    int listedAt(const QString &path) const;
    QVariantMap rowAt(int index) const;
    QString pathAt(int index) const;
    QStringList range(int from, int to) const;
    QStringList flipped(const QString &path) const;
    QStringList chosenBesides(const QString &path) const;
    QStringList withPicked(const QStringList &paths) const;
    int indexOf(const QString &path) const;
    int stepped(int by) const;
    void pick(int index, int modifiers);
    void setRoaming(bool roaming);
    void want(const QStringList &paths);
    void showChosen(const QStringList &paths, const QVariantList &rows);
    void moveCursor(const QString &path, int index);
    void followCursor();
    void refreshSoon();
    void refreshRows();
    void forgetOldNames();
    QRect touchedCells(const QRect &cells, int across) const;
    QStringList pathsIn(const QRect &cells, int across) const;
    int cornerOf(const QRect &cells, int across, bool right, bool bottom) const;
    QStringList boxed(const QStringList &paths) const;
    void dropBox();

    QPointer<RowModel> m_rows;
    int m_count = 0;
    bool m_multiple = false;
    bool m_keyedByPath = false;
    bool m_holding = false;
    QStringList m_wanted;
    QSet<QString> m_wantedSet;
    QStringList m_chosen;
    QSet<QString> m_chosenSet;
    QHash<QString, QVariantMap> m_outside;
    QHash<QString, Renamed> m_renamed;
    bool m_refreshDue = false;
    QVariantList m_chosenRows;
    int m_cursor = -1;
    bool m_roaming = false;
    bool m_madeByStep = false;
    QString m_cursorPath;
    QString m_anchorPath;
    QStringList m_pickedBefore;
    std::optional<Box> m_box;
    QString m_typedText;
    QTimer m_typed;
};
