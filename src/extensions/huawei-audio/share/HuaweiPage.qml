pragma ComponentBehavior: Bound
import QtQuick
import Mars.Kit

Item {
    id: page

    required property var device
    property string menuKey

    readonly property var openMenu: (huaweiState.control("menus") ?? ({}))[menuKey] ?? null

    width: parent ? parent.width : implicitWidth
    implicitHeight: pages.implicitHeight

    onOpenMenuChanged: if (!openMenu && pages.current === "menu") pages.home()

    Extension { id: ext }

    AccessoryState {
        id: huaweiState

        device: page.device
        extension: ext
        topicName: "earbuds"
        objectPrefix: "huawei"
        onReadyChanged: if (!ready) pages.home()
        onDeviceIdChanged: pages.startAt("main")
    }

    Pages {
        id: pages
        width: page.width

        Page {
            name: "main"
            HuaweiMain {
                width: parent.width
                earbuds: huaweiState
                onOpened: key => {
                    page.menuKey = key
                    pages.enter("menu")
                }
            }
        }

        Page {
            name: "menu"
            title: page.openMenu?.name ?? ""
            HuaweiMenu {
                width: parent.width
                earbuds: huaweiState
                menuKey: page.menuKey
            }
        }
    }
}
