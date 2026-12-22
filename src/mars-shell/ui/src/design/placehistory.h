#pragma once

#include <QList>
#include <QObject>
#include <QStringList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

class PlaceHistory : public QObject {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(bool canGoBack READ canGoBack NOTIFY canGoBackChanged)
    Q_PROPERTY(bool canGoForward READ canGoForward NOTIFY canGoForwardChanged)
public:
    static constexpr int kMostPlaces = 100;

    explicit PlaceHistory(QObject *parent = nullptr)
        : QObject(parent) {}

    bool canGoBack() const { return m_canGoBack; }
    bool canGoForward() const { return m_canGoForward; }

    Q_INVOKABLE void note(const QVariantMap &seen, bool arrowed, bool moved);
    Q_INVOKABLE bool step(int by);
    Q_INVOKABLE QVariantMap current() const;
    Q_INVOKABLE void clear();

Q_SIGNALS:
    void canGoBackChanged();
    void canGoForwardChanged();

private:
    struct Place {
        QVariantMap seen;
        bool arrowed;

        QString name() const { return seen.value(QStringLiteral("place")).toString(); }
        QString folder() const { return seen.value(QStringLiteral("folder")).toString(); }
        QStringList chosen() const { return seen.value(QStringLiteral("chosen")).toStringList(); }
    };

    static bool isMove(const Place &from, const Place &to);
    qsizetype nextAt(int by) const;
    void refreshSteps();

    QList<Place> m_places;
    qsizetype m_at = -1;
    bool m_canGoBack = false;
    bool m_canGoForward = false;
};
