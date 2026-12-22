#pragma once

#include <QMetaObject>
#include <QMimeData>
#include <QPointF>
#include <QPointer>
#include <QQuickItem>
#include <QQuickWindow>
#include <QtQml/qqmlregistration.h>

class QDropEvent;

class DragPointer : public QQuickItem {
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QPointF at READ at NOTIFY atChanged)
public:
    using QQuickItem::QQuickItem;

    QPointF at() const { return m_at; }
    bool eventFilter(QObject *watched, QEvent *event) override;

Q_SIGNALS:
    void atChanged();
    void ended();

protected:
    void itemChange(ItemChange change, const ItemChangeData &data) override;

private:
    void follow(const QDropEvent &event);
    void lookAgain();
    void letGo();

    QPointer<QQuickWindow> m_window;
    QPointer<const QMimeData> m_carried;
    QMetaObject::Connection m_frames;
    QPointF m_at;
    Qt::DropActions m_actions;
    Qt::MouseButtons m_buttons;
    Qt::KeyboardModifiers m_modifiers;
    bool m_over = false;
};
