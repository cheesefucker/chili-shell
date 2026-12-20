import QtQuick
import qs.components
import qs.effects
import qs.services

// The pictures to choose the wallpaper from.
Part {
    id: root

    property var pictures: []
    property bool ready: false

    icon: "image"
    title: "Wallpapers"

    Component.onCompleted: Daemon.send({
        cmd: "search",
        kind: "wallpapers",
        text: ""
    })

    Connections {
        target: Daemon

        function onResultsReceived(kind: string, text: string, items: var): void {
            if (kind !== "wallpapers")
                return;
            root.pictures = items;
            root.ready = true;
        }
    }

    Label {
        anchors.horizontalCenter: parent.horizontalCenter
        y: 60
        visible: root.ready && root.pictures.length === 0
        text: "No pictures"
        color: Theme.textDim
    }

    GridView {
        id: grid

        anchors {
            fill: parent
            topMargin: 8
            leftMargin: 10
            rightMargin: 2
            bottomMargin: 2
        }
        clip: true
        boundsBehavior: Flickable.DragOverBounds
        cellWidth: Math.floor(width / 4) * 2
        cellHeight: Math.round(cellWidth * 0.3) * 2
        model: root.pictures

        delegate: Item {
            id: cell

            required property var modelData
            readonly property bool current: modelData.id === Daemon.wallpaper

            width: grid.cellWidth
            height: grid.cellHeight

            Rectangle {
                id: frame

                width: parent.width - 8
                height: parent.height - 8
                color: Theme.low

                Dots {
                    anchors.centerIn: parent
                    visible: image.status === Image.Loading
                }

                Image {
                    id: image

                    anchors.fill: parent
                    asynchronous: true
                    fillMode: Image.PreserveAspectCrop
                    sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                    source: Qt.resolvedUrl(`file://${cell.modelData.id.split("/").map(encodeURIComponent).join("/")}`)
                }

                Rectangle {
                    width: parent.width
                    height: 22
                    anchors.bottom: parent.bottom
                    color: Theme.surface
                    visible: area.containsMouse || image.status === Image.Error

                    Label {
                        x: 6
                        width: parent.width - 12
                        height: parent.height
                        text: cell.modelData.title
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                    }
                }

                Rectangle {
                    anchors.fill: parent
                    color: "transparent"
                    border.width: cell.current ? 4 : 2
                    border.color: cell.current ? Theme.accent : area.containsMouse ? Theme.text : Theme.textDim
                }

                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: event => {
                        const place = mapToItem(root, event.x, event.y);
                        root.waves?.spawn(place.x, place.y + 28, 0.8, null);
                        Daemon.send({
                            cmd: "wallpaper",
                            path: cell.modelData.id
                        });
                    }
                }
            }
        }
    }
}
