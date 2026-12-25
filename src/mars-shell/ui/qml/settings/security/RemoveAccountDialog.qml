pragma ComponentBehavior: Bound
import QtQuick

WindowDialog {
    id: dialog

    property int uid: -1
    property string who
    property string userName
    property string home
    property bool deletesFiles: false
    signal confirmed(int uid, bool deletesFiles)

    function ask(person: int, name: string, account: string, folder: string): void {
        uid = person
        who = name
        userName = account
        home = folder
        deletesFiles = false
        open()
    }
    function confirm(): void {
        if (!isOpen)
            return
        close()
        confirmed(uid, deletesFiles)
    }

    component FilesChoice: CheckTile {
        id: choice
        required property string title
        required property string sub
        width: parent ? parent.width : 0
        pickOne: true
        Accessible.name: `${title}, ${sub}`
        Column {
            width: parent.width
            Txt { width: parent.width; elide: Text.ElideRight; text: choice.title }
            Txt { width: parent.width; elide: Text.ElideRight; role: "sub"; text: choice.sub }
        }
    }

    title: `Remove ${who}?`
    firstFocus: cancelButton

    Txt {
        width: parent.width
        role: "sub"
        wrapMode: Text.Wrap
        text: `The account ${dialog.userName} goes away, and they can’t sign in any more.`
    }
    Column {
        width: parent.width
        spacing: Tokens.gap
        FilesChoice {
            objectName: "users.remove.keep"
            title: "Keep their files"
            sub: `They stay in ${dialog.home}`
            chosen: !dialog.deletesFiles
            onToggled: dialog.deletesFiles = false
        }
        FilesChoice {
            objectName: "users.remove.delete"
            title: "Delete their files"
            sub: `Everything in ${dialog.home}. This can’t be undone.`
            chosen: dialog.deletesFiles
            onToggled: dialog.deletesFiles = true
        }
    }

    buttons: [
        Button {
            id: cancelButton
            filled: true
            text: "Cancel"
            onClicked: dialog.dismiss()
        },
        Button {
            filled: true
            tone: "danger"
            text: dialog.deletesFiles ? "Remove and delete files" : "Remove"
            onClicked: dialog.confirm()
        }
    ]
}
