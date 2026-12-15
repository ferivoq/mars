pragma ComponentBehavior: Bound
import QtQuick

Item {
    id: carry

    required property ChatView chatView
    property var message: null
    property string path
    property string liftedFrom
    property bool flying: false
    readonly property var documentKinds: ({ sheet: "spreadsheet" })

    function lift(lifted: var): void {
        message = lifted
        liftedFrom = chatView.place
        Core.call("inbox.named_file", chatView.placeArgs({ message: lifted.id }), (ok, answer) => {
            if (!ok)
                Core.logged("inbox: name a dragged file")(ok, answer)
            else if (carry.message?.id === lifted.id)
                carry.path = answer.path
        })
    }
    function letGo(): void {
        path = ""
        message = null
        if (!flying)
            liftedFrom = ""
    }

    Drag.dragType: Drag.Automatic
    Drag.supportedActions: Qt.CopyAction
    Drag.proposedAction: Qt.CopyAction
    Drag.mimeData: ({ "text/uri-list": Shell.fileUrl(path).toString() })
    Drag.imageSource: picture.url
    Drag.hotSpot: picture.hotSpot
    Drag.active: path !== "" && picture.ready
    Drag.onDragStarted: flying = true
    Drag.onDragFinished: {
        flying = false
        letGo()
    }

    MessageMedia { id: media; message: carry.message ?? ({}) }
    CarriedPicture {
        id: picture
        wanted: carry.path !== ""
        files: carry.path === "" ? [] : [({
            path: carry.path,
            name: Format.baseName(carry.path),
            image: media.photo,
            thumb: media.film ? media.still : "",
            kind: media.film ? "video" : carry.documentKinds[carry.message.doc_kind] ?? carry.message.doc_kind ?? ""
        })]
    }
}
