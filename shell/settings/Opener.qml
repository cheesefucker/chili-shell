import QtQuick
import Quickshell.Widgets
import qs.components
import qs.effects
import qs.services

// What opens one kind of things. Its programs unfold below.
Item {
    id: root

    required property string name
    property Waves waves: null
    readonly property var opener: Openers.find(name)
    readonly property bool open: Openers.opened === name
    readonly property string now: opener?.choice !== "missing" ? opener?.program?.id ?? "" : ""
    readonly property string sought: search.text.trim().toLowerCase()
    readonly property var choices: {
        if (!open || !opener)
            return [];
        if (!Openers.every)
            return opener.programs;
        return Openers.programs.filter(program => program.name.toLowerCase().includes(sought)).slice(0, 40);
    }

    implicitHeight: head.height + (open ? box.height + 14 : 0)

    Item {
        id: head

        width: parent.width
        height: Math.max(60, names.height + 20)

        Column {
            id: names

            x: 18
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 36 - key.width - 16

            Words {
                width: parent.width
                text: root.opener?.title ?? ""
                elide: Text.ElideRight
            }

            Label {
                width: parent.width
                visible: text !== ""
                text: root.opener ? Openers.tell(root.opener) : ""
                textFormat: Text.PlainText
                font.pixelSize: 14
                color: root.opener?.choice === "missing" ? Theme.error : Theme.dull
                wrapMode: Text.Wrap
            }
        }

        Rectangle {
            id: key

            anchors.right: parent.right
            anchors.rightMargin: 16
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(260, root.width * 0.42)
            height: 36
            radius: Theme.radius
            color: area.containsMouse ? Theme.hover : "transparent"
            border.width: 1
            border.color: root.open || area.containsMouse ? Theme.text : Theme.edge

            IconImage {
                id: picture

                x: 10
                anchors.verticalCenter: parent.verticalCenter
                implicitSize: 20
                visible: root.now !== ""
                source: visible ? Apps.icon(root.opener.program, "") : ""
            }

            Label {
                x: picture.visible ? 40 : 14
                width: parent.width - x - 34
                height: parent.height
                text: root.opener?.program?.name ?? "Nothing"
                textFormat: Text.PlainText
                color: root.opener?.choice === "set" || root.opener?.choice === "part" ? Theme.text : Theme.dull
                elide: Text.ElideRight
            }

            Icon {
                x: parent.width - 30
                width: 22
                height: parent.height
                text: root.open ? "expand_less" : "expand_more"
                color: Theme.dull
            }

            MouseArea {
                id: area

                anchors.fill: parent
                hoverEnabled: true
                onClicked: {
                    search.text = "";
                    Openers.unfold(root.name);
                }
            }
        }
    }

    Column {
        id: box

        x: 18
        y: head.height
        width: parent.width - 34
        visible: root.open
        spacing: 10

        Field {
            id: search

            width: parent.width
            visible: Openers.every
            placeholder: "Find a program"
        }

        Flow {
            width: parent.width
            spacing: 6

            Repeater {
                model: root.choices

                Rectangle {
                    id: choice

                    required property var modelData
                    readonly property bool active: modelData.id === root.now && root.opener.choice !== "nobody"

                    width: Math.min(face.width + 24, box.width)
                    height: 36
                    radius: Theme.radius
                    color: over.containsMouse ? Theme.hover : "transparent"
                    border.width: 1
                    border.color: active || over.containsMouse ? Theme.text : Theme.edge

                    Charge {
                        anchors.fill: parent
                        visible: choice.active
                    }

                    Row {
                        id: face

                        x: 12
                        height: parent.height
                        spacing: 9

                        IconImage {
                            anchors.verticalCenter: parent.verticalCenter
                            implicitSize: 20
                            source: Apps.icon(choice.modelData, "")
                        }

                        Label {
                            height: parent.height
                            text: choice.modelData.name
                            textFormat: Text.PlainText
                            color: choice.active || over.containsMouse ? Theme.text : Theme.dull
                        }
                    }

                    Press {
                        target: face
                        down: over.pressed
                    }

                    MouseArea {
                        id: over

                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: {
                            root.waves?.tear(0.4);
                            Openers.choose(root.name, choice.modelData.id);
                        }
                    }
                }
            }
        }

        Row {
            spacing: 8

            Button {
                text: Openers.every ? "Fitting" : "All programs"
                onClicked: {
                    search.text = "";
                    Openers.every = !Openers.every;
                }
            }

            Button {
                visible: !!root.opener?.sample
                text: "Try"
                onClicked: Openers.attempt(root.opener.sample)
            }

            Button {
                visible: root.opener?.choice !== "nobody"
                text: "Forget"
                onClicked: {
                    root.waves?.tear(0.4);
                    Openers.choose(root.name, "");
                }
            }
        }
    }
}
