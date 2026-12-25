#pragma once

#include <QQuickItem>
#include <QtQml/qqmlregistration.h>

class BeforeFrame : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
public:
    using QQuickItem::QQuickItem;

    Q_INVOKABLE void ask() { polish(); }

Q_SIGNALS:
    void due();

protected:
    void updatePolish() override { Q_EMIT due(); }
};
