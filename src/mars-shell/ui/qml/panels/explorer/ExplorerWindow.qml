pragma ComponentBehavior: Bound
import QtQuick

AppWindow {
    id: explorerWindow

    required property int key
    required property ExplorerApp app
    readonly property string token: app.tokenOf(key)
    readonly property string askedFolder: app.asked[key]?.folder ?? ""
    readonly property var crumbs: fileBrowser.trail
    readonly property list<var> drives: drivesTopic.list
    property Item dropOver: null
    property string dropAction: ""
    property string dropInto: ""
    property int dropOffer: Qt.IgnoreAction
    readonly property bool dropRefused: dropAction === "" || drops.refuses(dropAction, dropInto)
    property var shownDrive: null
    property string driveNote: ""
    property string shownStatus: ""
    readonly property string statusNow: fileBrowser.rowsReady ? status() : ""
    readonly property bool keysElsewhere: Shell.inBrowser && !active
    readonly property bool keysTaken: keysElsewhere || confirmDialog.isOpen || clashQuestion.isOpen || passwordQuestion.isOpen || renameMany.isOpen
                                      || serverConnect.isOpen
                                      || fileBrowser.menu.open || fileBrowser.drawing
    readonly property bool typing: fileBrowser.Window.activeFocusItem instanceof TextInput

    function shows(folder: string): bool {
        return !fileBrowser.elsewhere && fileBrowser.target === folder
    }
    function reveal(paths: list<string>): void {
        fileBrowser.goToFiles(fileBrowser.target, paths)
        if (!active)
            raise()
    }
    function status(): string {
        const count = fileBrowser.fileCount
        const chosen = fileBrowser.chosenFiles
        const base = chosen.length > 0 ? `${Format.number(chosen.length)} of ${Format.number(count)} selected${fileBrowser.chosenSize.text !== "" ? ", " + fileBrowser.chosenSize.text : ""}` : Format.count(count, "item", "items")
        const drive = drops.driveOf(fileBrowser.folder)
        const free = drive !== "" ? explorerWindow.drives.find(row => row.path === drive)?.free ?? null : null
        const line = free !== null && !fileBrowser.elsewhere ? `${base} · ${Format.bytes(free)} free` : base
        return driveNote !== "" ? `${driveNote} · ${line}` : line
    }
    function shownLocation(): string {
        return choices.inTrash ? "trash:" : fileBrowser.target !== "" ? fileBrowser.target : fileBrowser.homeFolder
    }
    function noteDrive(): void {
        const top = drops.driveOf(fileBrowser.target)
        shownDrive = top !== "" ? drives.find(row => row.path === top) ?? null : null
    }
    function leaveGoneDrive(): void {
        const gone = shownDrive !== null && drivesTopic.ready && !drives.some(row => row.mounted && row.path === shownDrive.path)
        if (gone) {
            const name = shownDrive.name
            fileBrowser.history.unrecorded(() => fileBrowser.goTo(fileBrowser.homeFolder))
            driveNote = `“${name}” was disconnected`
        }
        noteDrive()
    }
    function trashOrPurge(paths: list<string>): void {
        if (choices.inTrash)
            choices.askToDeleteForever(fileBrowser.chosenFiles.filter(row => paths.includes(row.path)))
        else
            choices.trash(paths)
    }
    function hovered(into: string, drag: var, over: Item): void {
        if (dropOver === over && dropInto === into && dropOffer === drag.proposedAction)
            return
        dropOver = over
        dropInto = into
        dropOffer = drag.proposedAction
        dropAction = drops.actionFor(drag, into)
        drops.check(into)
    }

    name: token
    title: fileBrowser.elsewhere ? fileBrowser.elsewhere.name : crumbs.length > 0 ? crumbs[crumbs.length - 1].name : "Files"
    implicitWidth: Tokens.explorerWidth
    implicitHeight: Tokens.explorerHeight
    shown: true
    onClosed: explorerWindow.app.closed(key)
    onDrivesChanged: leaveGoneDrive()
    onStatusNowChanged: if (statusNow !== "") shownStatus = statusNow

    Topic { id: drivesTopic; name: "drives.list/all" }
    JobDetails {
        id: jobDetails
        menu: fileBrowser.menu
        jobs: explorerWindow.app.jobs
    }
    FileDrops {
        id: drops
        browser: fileBrowser
        drives: explorerWindow.drives
        trashes: trashPlace.trashes
        packedIn: fileBrowser.targetArchiveWritable ? fileBrowser.targetArchive.path : ""
        onTrashStarted: job => undoing.follow(job)
    }
    ExplorerMenu {
        id: choices
        browser: fileBrowser
        app: explorerWindow.app
        window: explorerWindow.token
        asking: foreverAsk
        previewOn: explorerWindow.app.asked[explorerWindow.key]?.preview ?? false
        onTrashStarted: job => undoing.follow(job)
    }
    DeleteForever {
        id: foreverAsk
        confirm: confirmDialog
    }

    ExplorerUndo {
        id: undoing
        browser: fileBrowser
        asking: foreverAsk
        window: explorerWindow.token
    }

    FileBrowser {
        id: fileBrowser
        entersArchives: true
        measuresFolders: true
        windowToken: explorerWindow.token
        renamesPacked: (path, name, answered) => Core.call("fileops.rename", { path: path, name: name, window: explorerWindow.token }, answered)
        renamesMany: paths => renameMany.made().ask(paths)
        connects: address => serverConnect.made().connect(address)
        trashes: paths => explorerWindow.trashOrPurge(paths)
        anchors.fill: parent
        focus: true
        multiple: true
        carries: true
        escapeClearsChoice: true
        refusedOver: explorerWindow.dropRefused ? explorerWindow.dropOver : null
        justNowShown: false
        previewShown: choices.previewOn
        order: explorerWindow.app.asked[explorerWindow.key]?.order ?? "name"
        orderKeptBy: "explorer"
        hiddenShown: explorerWindow.app.asked[explorerWindow.key]?.hidden ?? false
        folder: explorerWindow.askedFolder === "trash:" ? "" : explorerWindow.askedFolder
        elsewhere: explorerWindow.askedFolder === "trash:" ? trashPlace.place : null
        chosen: explorerWindow.app.asked[explorerWindow.key]?.chosen ?? []
        fileVerbs: choices
        onNewWindowAsked: folder => explorerWindow.app.openFolders([folder])
        moreChoices: () => choices.moreChoices()
        arrivals: explorerWindow.app.jobs.destinations
        side.skipped: ["devices"]
        side.tail: [
            ExplorerDrives {
                width: fileBrowser.side.rowWidth
                browser: fileBrowser
                confirm: confirmDialog
                rows: explorerWindow.drives
                onConnectAsked: serverConnect.made().choose()
            }
        ]
        side.foot: [TrashPlace { id: trashPlace; browser: fileBrowser }]

        property string wentTo: ""
        function went(): void {
            if (target !== "" && target !== wentTo && !history.peeking) {
                wentTo = target
                Core.send("explorer.went", { folder: target })
            }
            explorerWindow.noteDrive()
        }
        onTargetChanged: {
            explorerWindow.driveNote = ""
            Qt.callLater(went)
        }
        onActivated: path => choices.open(chosenFiles.length > 0 ? chosenFiles : [rowAt(rows.indexOf(rowId(path)))])
        onProgressAsked: (from, job, place) => jobDetails.show(from, job, place)
        onDropHovered: (into, drag, over) => explorerWindow.hovered(into, drag, over)
        onDropLeft: over => {
            if (explorerWindow.dropOver !== over)
                return
            explorerWindow.dropOver = null
            explorerWindow.dropAction = ""
            drops.forget()
        }
        onDroppedOn: (into, drop) => {
            explorerWindow.dropOver = null
            explorerWindow.dropAction = ""
            if (drops.drop(drop, into, explorerWindow.token))
                dragPeek.end(true)
        }

        Column {
            width: parent.width
            Hairline { width: parent.width }
            Item {
                width: parent.width
                height: Math.max(statusLine.implicitHeight, trashActions.height)
                Footer {
                    id: statusLine
                    width: parent.width - 2 * statusLine.inset - (trashActions.visible ? trashActions.width : 0)
                    anchors.verticalCenter: parent.verticalCenter
                    bottomPadding: Tokens.relatedGap
                    topPadding: Tokens.relatedGap
                    wrapMode: Text.NoWrap
                    elide: Text.ElideRight
                    text: explorerWindow.shownStatus
                }
                Row {
                    id: trashActions
                    visible: choices.inTrash
                    anchors.right: parent.right
                    anchors.rightMargin: statusLine.inset
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: Tokens.controlGap
                    Button {
                        visible: fileBrowser.chosenFiles.length > 0
                        text: "Restore"
                        onClicked: choices.restore(fileBrowser.chosenFiles)
                    }
                    Button {
                        visible: fileBrowser.fileCount > 0
                        text: "Empty Trash…"
                        onClicked: choices.askToEmpty()
                    }
                }
            }
        }
    }

    Connections {
        target: fileBrowser.history
        function onPeekingChanged(): void { Qt.callLater(fileBrowser.went) }
    }

    TextZoomKeys { active: !explorerWindow.keysElsewhere }

    ConfirmDialog { id: confirmDialog }

    ClashQuestion {
        id: clashQuestion
        window: explorerWindow.token
        app: explorerWindow.app
        browser: fileBrowser
    }

    PasswordQuestion {
        id: passwordQuestion
        window: explorerWindow.token
        app: explorerWindow.app
        browser: fileBrowser
    }

    DialogOnDemand {
        id: serverConnect
        file: "ServerConnect.qml"
        given: ({ window: explorerWindow.token, browser: fileBrowser })
    }

    DialogOnDemand {
        id: renameMany
        file: "RenameMany.qml"
        given: ({ window: explorerWindow.token, browser: fileBrowser })
    }

    Shortcut { sequence: "Ctrl+N"; enabled: !explorerWindow.keysTaken && !explorerWindow.typing; onActivated: explorerWindow.app.openFolders([explorerWindow.shownLocation()]) }
    Shortcut { sequences: ["Ctrl+Return", "Ctrl+Enter"]; enabled: !explorerWindow.keysTaken && !explorerWindow.typing; onActivated: choices.openInNewWindows(fileBrowser.chosenFiles) }
    Shortcut { sequence: "Ctrl+Shift+C"; enabled: !explorerWindow.keysTaken && !explorerWindow.typing; onActivated: choices.copyPaths(fileBrowser.chosen) }
    Shortcut { sequence: "Ctrl+P"; enabled: !explorerWindow.keysTaken && !fileBrowser.inColumns; onActivated: choices.showPreview(!choices.previewOn) }
    Shortcut { sequences: ["Alt+Return", "Alt+Enter"]; enabled: !explorerWindow.keysTaken; onActivated: choices.openProperties(fileBrowser.chosen) }
    Shortcut { sequence: "Ctrl+C"; enabled: !explorerWindow.keysTaken; onActivated: choices.copy(fileBrowser.chosen) }
    Shortcut { sequence: "Ctrl+X"; enabled: !explorerWindow.keysTaken; onActivated: choices.cut(fileBrowser.chosen) }
    Shortcut { sequence: "Ctrl+V"; enabled: !explorerWindow.keysTaken; onActivated: choices.paste(fileBrowser.targetCanChange ? fileBrowser.target : "") }
    Shortcut { sequence: "Ctrl+K"; enabled: !explorerWindow.keysTaken && !explorerWindow.typing; onActivated: serverConnect.made().choose() }
    Shortcut { sequence: "Ctrl+Z"; enabled: !explorerWindow.keysTaken; onActivated: undoing.undo() }
    Shortcut { sequence: "Del"; enabled: !explorerWindow.keysTaken; onActivated: fileBrowser.trashChosen() }
    Shortcut { sequence: "Shift+Del"; enabled: !explorerWindow.keysTaken; onActivated: choices.askToDeleteForever(fileBrowser.chosenFiles) }
}
