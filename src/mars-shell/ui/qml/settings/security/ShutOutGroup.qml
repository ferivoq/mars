pragma ComponentBehavior: Bound
import QtQuick

Column {
    id: shutOut

    required property SettingsPage page
    required property var programs
    readonly property list<string> keys: programs.map(program => program.id)

    width: parent ? parent.width : 0
    visible: keys.length > 0
    onKeysChanged: order.follow(keys)
    Component.onCompleted: order.follow(keys)

    KeyOrder { id: order }

    Header { text: "Running, but shut out" }
    SettingsGroup {
        Repeater {
            model: order
            SettingsRow {
                id: row
                required property string key
                readonly property var program: shutOut.programs.find(program => program.id === row.key) ?? ({})
                title: program.program ?? ""
                sub: `Port ${program.port ?? ""}. Other devices can’t reach it.`
                trail: Component {
                    Button {
                        objectName: "firewall.letIn." + row.key
                        text: "Allow"
                        filled: true
                        enabled: !allowing.running
                        onClicked: allowing.run("", done => shutOut.page.runFor(row.key, "firewall.allow", { name: row.program.program, ports: row.program.port, protocol: "tcp" }, done))
                        InFlight { id: allowing }
                    }
                }
            }
        }
    }
    Footer { text: "Allowed apps open on trusted networks." }
}
