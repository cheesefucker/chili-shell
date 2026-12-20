import QtQuick
import qs.components
import qs.effects
import qs.popups
import qs.services

// All settings: the pages on one plate, and the open one on another. A wire goes from its name.
Item {
    id: root

    // The room on the screen.
    required property size room
    property real warm: 1
    property bool moving: false
    readonly property bool slim: room.width < 900
    readonly property real listWidth: slim ? 68 : 270
    readonly property real gap: slim ? 22 : 52
    readonly property string current: Pages.shown(Panels.page) ? Panels.page : "appearance"
    property string query

    function pick(name: string): void {
        search.text = "";
        Panels.page = name;
    }

    function step(way: int): void {
        const order = Pages.order;
        pick(order[(order.indexOf(current) + way + order.length) % order.length]);
    }

    implicitWidth: Math.round(Math.min(1160, room.width) / 2) * 2
    implicitHeight: Math.round(Math.min(800, room.height) / 2) * 2
    focus: true
    Component.onCompleted: {
        Health.look();
        Openers.look();
        side.waves.tear(0.9);
        plate.waves.tear(0.9);
    }
    onCurrentChanged: plate.waves.tear(0.8)
    Keys.onPressed: event => {
        event.accepted = true;
        if (event.key === Qt.Key_Escape)
            Panels.close();
        else if (event.key === Qt.Key_Down || event.key === Qt.Key_Tab)
            step(1);
        else if (event.key === Qt.Key_Up || event.key === Qt.Key_Backtab)
            step(-1);
        else if (!slim && /^[^\x00-\x20\x7f-\x9f]+$/.test(event.text) && !(event.modifiers & Qt.ControlModifier)) {
            search.input.forceActiveFocus();
            search.input.insert(search.input.length, event.text);
        } else
            event.accepted = false;
    }

    Tube {
        id: side

        width: root.listWidth
        height: parent.height
        warm: Math.max(0, Math.min(1, root.warm * 1.3))
        fault: 1.1
        moving: root.moving

        Surface {
            anchors.fill: parent
        }

        MouseArea {
            anchors.fill: parent
            onPressed: root.forceActiveFocus()
        }

        Icon {
            x: 14
            y: 12
            width: 24
            height: 36
            visible: !root.slim
            text: "search"
            color: search.input.activeFocus ? Theme.accent : Theme.dull
        }

        FocusScope {
            x: 44
            y: 12
            width: parent.width - 56
            height: 36
            visible: !root.slim

            Field {
                id: search

                anchors.fill: parent
                placeholder: "Find a setting"
                onTyped: root.query = text
                Keys.onEscapePressed: {
                    if (text === "")
                        Panels.close();
                    text = "";
                    root.forceActiveFocus();
                }
            }
        }

        Rule {
            y: 58
            width: parent.width
            visible: !root.slim
        }

        Flickable {
            id: scroll

            anchors {
                fill: parent
                topMargin: root.slim ? 10 : 60
                bottomMargin: 8
            }
            clip: true
            contentHeight: names.height
            boundsBehavior: Flickable.StopAtBounds

            Charge {
                x: 8
                y: names.lit ? Math.round(mark.value) : 0
                width: parent.width - 16
                height: 38
                visible: names.lit !== null && !page.searching
            }

            Column {
                id: names

                property Item lit: null

                width: parent.width

                Repeater {
                    model: Pages.groups

                    Column {
                        id: group

                        required property var modelData
                        required property int index

                        width: names.width

                        Words {
                            x: 20
                            height: 34
                            topPadding: 8
                            visible: !root.slim
                            text: group.modelData.title
                            font.pixelSize: 13
                            color: Theme.textDim
                        }

                        Rectangle {
                            visible: root.slim && group.index > 0
                            x: 16
                            width: parent.width - 32
                            height: 1
                            color: Theme.edge
                        }

                        Repeater {
                            model: group.modelData.pages.filter(Pages.shown)

                            Item {
                                id: entry

                                required property string modelData
                                readonly property var about: Pages.pages[modelData]
                                readonly property bool active: modelData === root.current && !page.searching
                                // In the list.
                                readonly property real place: group.y + y

                                width: names.width
                                height: 38

                                function tell(): void {
                                    if (modelData === root.current)
                                        names.lit = this;
                                }

                                Component.onCompleted: tell()

                                Connections {
                                    target: root

                                    function onCurrentChanged(): void {
                                        entry.tell();
                                    }
                                }

                                Rectangle {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 8
                                    radius: Theme.radius
                                    color: Theme.hover
                                    visible: area.containsMouse && !entry.active
                                }

                                Item {
                                    id: face

                                    anchors.fill: parent

                                    Icon {
                                        x: 20
                                        width: 28
                                        height: parent.height
                                        text: entry.about.icon
                                        color: entry.active ? Theme.accent : area.containsMouse ? Theme.text : Theme.dull
                                    }

                                    Words {
                                        x: 58
                                        width: parent.width - x - 44
                                        height: parent.height
                                        visible: !root.slim
                                        text: entry.about.title
                                        color: entry.active || area.containsMouse ? Theme.text : Theme.dull
                                        elide: Text.ElideRight
                                    }

                                    // How much there is to look at.
                                    Words {
                                        readonly property int count: entry.about.badge?.() ?? 0

                                        x: root.slim ? parent.width - 22 : parent.width - width - 22
                                        height: root.slim ? 20 : parent.height
                                        visible: count > 0
                                        text: count
                                        font.pixelSize: root.slim ? 13 : Theme.letters
                                        color: Theme.error
                                    }
                                }

                                Press {
                                    target: face
                                    down: area.pressed
                                }

                                MouseArea {
                                    id: area

                                    anchors.fill: parent
                                    hoverEnabled: true
                                    onClicked: {
                                        root.forceActiveFocus();
                                        root.pick(entry.modelData);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Spring {
        id: mark

        target: names.lit?.place ?? 0
        stiffness: 420
        damping: 32
        precision: 0.05
    }

    Tube {
        id: plate

        x: root.listWidth + root.gap
        width: parent.width - x
        height: parent.height
        warm: Math.max(0, Math.min(1, root.warm * 1.3 - 0.3))
        fault: 1.1
        moving: root.moving

        Surface {
            anchors.fill: parent
            bright: true
        }

        MouseArea {
            anchors.fill: parent
            onPressed: root.forceActiveFocus()
        }

        Page {
            id: page

            anchors.fill: parent
            name: root.current
            query: root.query
            waves: plate.waves
        }
    }

    Wire {
        leash: true
        from: Item {
            readonly property bool seen: root.warm > 0.4
            readonly property real lit: root.warm

            x: root.listWidth
            y: Math.max(20, Math.min(root.height - 20, page.searching ? 30 : scroll.y - scroll.contentY + mark.value + 19))
        }
        to: Item {
            readonly property bool seen: true
            readonly property real lit: 1

            x: plate.x
            width: plate.width
            height: plate.height
        }
    }
}
