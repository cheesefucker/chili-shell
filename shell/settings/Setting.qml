import QtQuick
import qs.components
import qs.effects
import qs.services

// One thing that can be set: its name, what it is, and what changes it.
Item {
    id: root

    required property var row
    property Waves waves: null
    readonly property string key: row.key ?? ""
    readonly property var now: key !== "" ? Prefs.read(key) : row.read ? row.read() : undefined
    readonly property bool live: row.live ? row.live() : true
    readonly property string detail: typeof row.detail === "function" ? row.detail() : row.detail ?? ""
    readonly property bool narrow: width < 560
    readonly property bool part: ["part", "opener"].includes(row.kind)
    // The control takes a line of its own.
    readonly property bool below: ["list", "checks", "tubes"].includes(row.kind) || narrow && !["switch", "button", "need"].includes(row.kind)
    readonly property real side: below ? width - 32 : row.wide ? Math.min(470, width * 0.64) : Math.min(330, width * 0.48)

    function write(next: var): void {
        if (key !== "")
            Prefs.write(key, next);
        else
            row.write(next);
    }

    implicitHeight: part ? control.height : below ? head.height + control.height + 14 : Math.max(60, head.height)
    opacity: live ? 1 : 0.45
    enabled: live

    HoverHandler {
        id: hover
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: 4
        radius: Theme.radius
        color: Theme.hover
        opacity: 0.45
        visible: hover.hovered && !root.part
    }

    // What is not as it comes has a mark.
    Rectangle {
        x: 5
        y: 20
        width: 3
        height: head.height - 40
        radius: 1.5
        color: Theme.accent
        visible: root.key !== "" && Prefs.changed(root.key)
    }

    Item {
        id: head

        visible: !root.part
        width: parent.width - (root.below ? 0 : control.width + 24)
        height: names.height + 20

        Column {
            id: names

            x: 18
            y: 10
            width: parent.width - 18 - 40
            topPadding: detail.visible ? 0 : 10
            bottomPadding: topPadding

            Words {
                width: parent.width
                text: root.row.title
                elide: Text.ElideRight
            }

            Label {
                id: detail

                width: parent.width
                visible: text !== ""
                text: root.detail
                textFormat: Text.PlainText
                font.pixelSize: 14
                color: Theme.dull
                wrapMode: Text.Wrap
            }
        }

        IconButton {
            x: parent.width - width - 4
            anchors.verticalCenter: parent.verticalCenter
            visible: hover.hovered && root.key !== "" && Prefs.changed(root.key)
            icon: "restart_alt"
            ink: Theme.accent
            onClicked: {
                root.waves?.tear(0.4);
                Prefs.reset(root.key);
            }
        }
    }

    Loader {
        id: control

        x: root.part ? 0 : root.below ? 18 : root.width - width - 16
        y: root.part ? 0 : root.below ? head.height : Math.round((root.height - height) / 2)
        width: root.part ? root.width : ["switch", "button", "need"].includes(root.row.kind) ? implicitWidth : root.side
        sourceComponent: ({
                "switch": toggle,
                slider: slider,
                choice: choice,
                text: field,
                list: list,
                checks: checks,
                button: button,
                need: need,
                opener: opener,
                part: piece,
                tubes: tubes
            })[root.row.kind]
    }

    Component {
        id: toggle

        Toggle {
            checked: root.now === true
            onClicked: root.write(!checked)
        }
    }

    Component {
        id: button

        Button {
            icon: root.row.icon
            implicitWidth: 64
            implicitHeight: 34
            onClicked: root.row.run()
        }
    }

    Component {
        id: need

        Need {
            name: root.row.need
            onPressed: root.waves?.tear(0.4)
        }
    }

    Component {
        id: opener

        Opener {
            name: root.row.opener
            waves: root.waves
        }
    }

    Component {
        id: choice

        Choice {
            options: root.row.options
            current: root.now ?? ""
            onPicked: name => root.write(name)
        }
    }

    Component {
        id: slider

        Amount {
            row: root.row
            now: root.now ?? 0
            onPicked: next => root.write(next)
        }
    }

    Component {
        id: field

        Entry {
            now: root.now ?? ""
            hint: root.row.hint ?? ""
            onPicked: next => root.write(next)
        }
    }

    Component {
        id: list

        Names {
            now: root.now ?? []
            hint: root.row.hint ?? ""
            onPicked: next => root.write(next)
        }
    }

    Component {
        id: checks

        Checks {
            options: root.row.options
            least: root.row.least ?? 0
            now: root.now ?? []
            onPicked: next => root.write(next)
        }
    }

    Component {
        id: tubes

        Tubes {}
    }

    Component {
        id: piece

        Loader {
            height: typeof root.row.tall === "function" ? root.row.tall() : root.row.tall
            source: Qt.resolvedUrl(`../parts/${root.row.source}.qml`)
            onLoaded: item.waves = root.waves
        }
    }
}
