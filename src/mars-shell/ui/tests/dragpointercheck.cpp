#include <cstdio>
#include <memory>

#include <QDragEnterEvent>
#include <QDragLeaveEvent>
#include <QGuiApplication>
#include <QMimeData>
#include <QQuickWindow>

#include "design/dragpointer.h"

namespace {

int wrong = 0;

void expect(const char *what, bool holds)
{
    if (holds)
        return;
    ++wrong;
    std::printf("DIFF %s\n", what);
}

class Target : public QQuickItem
{
public:
    explicit Target(QQuickItem *parent)
        : QQuickItem(parent)
    {
        setSize(QSizeF(100, 100));
        setFlag(ItemAcceptsDrops);
    }

    int entered = 0;
    int dropped = 0;

protected:
    void dragEnterEvent(QDragEnterEvent *event) override
    {
        ++entered;
        event->accept();
    }
    void dropEvent(QDropEvent *event) override
    {
        ++dropped;
        event->accept();
    }
};

}

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    QQuickWindow window;
    window.resize(100, 100);
    DragPointer pointer;
    pointer.setParentItem(window.contentItem());
    int ended = 0;
    QObject::connect(&pointer, &DragPointer::ended, [&ended] { ++ended; });
    QMimeData carried;
    carried.setText("a");

    auto first = std::make_unique<Target>(window.contentItem());
    QDragEnterEvent enter(QPointF(20, 30), Qt::CopyAction, &carried, Qt::LeftButton, Qt::NoModifier);
    QCoreApplication::sendEvent(&window, &enter);
    expect("the pointer is where the drag entered", pointer.at() == QPointF(20, 30));
    expect("the target under it was entered", first->entered == 1);

    first.reset();
    Target second(window.contentItem());
    Q_EMIT window.afterAnimating();
    expect("a target that came under a still drag is entered with the next frame", second.entered == 1);
    Q_EMIT window.afterAnimating();
    expect("and only once", second.entered == 1);

    QDragLeaveEvent leave;
    QCoreApplication::sendEvent(&window, &leave);
    expect("the end waits until the leave was delivered", ended == 0);
    QCoreApplication::processEvents();
    expect("a leave ends the drag once", ended == 1);
    Q_EMIT window.afterAnimating();
    expect("nothing is looked at after the end", second.entered == 1);

    auto gone = std::make_unique<Target>(window.contentItem());
    QDragEnterEvent again(QPointF(20, 30), Qt::CopyAction, &carried, Qt::LeftButton, Qt::NoModifier);
    QCoreApplication::sendEvent(&window, &again);
    gone.reset();
    Target third(window.contentItem());
    QDropEvent drop(QPointF(20, 30), Qt::CopyAction, &carried, Qt::LeftButton, Qt::NoModifier);
    QCoreApplication::sendEvent(&window, &drop);
    expect("a drop before the next frame goes to what is under it now", third.dropped == 1);
    QCoreApplication::processEvents();
    expect("and ends the drag", ended == 2);

    std::printf("%d wrong\n", wrong);
    return wrong == 0 ? 0 : 1;
}
