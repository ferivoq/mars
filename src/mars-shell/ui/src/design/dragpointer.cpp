#include "dragpointer.h"

#include <QCoreApplication>
#include <QDragMoveEvent>

bool DragPointer::eventFilter(QObject *watched, QEvent *event) {
    switch (event->type()) {
    case QEvent::DragEnter:
    case QEvent::DragMove:
        follow(*static_cast<const QDropEvent *>(event));
        break;
    case QEvent::Drop:
        follow(*static_cast<const QDropEvent *>(event));
        lookAgain();
        letGo();
        break;
    case QEvent::DragLeave:
        letGo();
        break;
    default:
        break;
    }
    return QQuickItem::eventFilter(watched, event);
}

void DragPointer::itemChange(ItemChange change, const ItemChangeData &data) {
    if (change == ItemSceneChange) {
        letGo();
        if (m_window)
            m_window->removeEventFilter(this);
        m_window = data.window;
        if (m_window)
            m_window->installEventFilter(this);
    }
    QQuickItem::itemChange(change, data);
}

void DragPointer::follow(const QDropEvent &event) {
    if (!isEnabled())
        return;
    m_carried = event.mimeData();
    m_actions = event.possibleActions();
    m_buttons = event.buttons();
    m_modifiers = event.modifiers();
    if (!m_over) {
        m_over = true;
        m_frames =
            connect(m_window.data(), &QQuickWindow::afterAnimating, this, &DragPointer::lookAgain);
    }
    if (m_at == event.position())
        return;
    m_at = event.position();
    Q_EMIT atChanged();
}

void DragPointer::lookAgain() {
    if (!m_carried)
        return;
    QDragMoveEvent stillHere(m_at, m_actions, m_carried.data(), m_buttons, m_modifiers);
    QCoreApplication::sendEvent(m_window.data(), &stillHere);
}

void DragPointer::letGo() {
    if (!m_over)
        return;
    m_over = false;
    m_carried = nullptr;
    disconnect(m_frames);
    QMetaObject::invokeMethod(this, &DragPointer::ended, Qt::QueuedConnection);
}
