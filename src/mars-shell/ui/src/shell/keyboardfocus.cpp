#include "keyboardfocus.h"

#include <QGuiApplication>
#include <QtWaylandClient/private/qwaylanddisplay_p.h>
#include <QtWaylandClient/private/qwaylandinputdevice_p.h>
#include <QtWaylandClient/private/qwaylandintegration_p.h>

void forgetFocusOnceTheKeyboardIsGone()
{
    QObject::connect(qGuiApp, &QGuiApplication::focusWindowChanged, qGuiApp, [](QWindow *focused) {
        if (focused)
            return;
        auto *display = QtWaylandClient::QWaylandIntegration::instance()->display();
        if (auto *seat = display->defaultInputDevice())
            display->handleKeyboardFocusChanged(seat);
    });
}
