import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

Rectangle {
    id: root

    property string icon
    property string title
    property string detail
    property bool active: false
    property bool busy: false
    property alias extra: extra.data
    signal clicked

    width: ListView.view?.width ?? 0
    implicitHeight: column.implicitHeight
    radius: 20
    color: active ? Theme.secondaryContainer : Theme.surfaceContainer

    Column {
        id: column

        width: parent.width

        Item {
            width: parent.width
            height: 64

            RowLayout {
                anchors {
                    fill: parent
                    leftMargin: 18
                    rightMargin: 18
                }
                spacing: 16

                Icon {
                    text: root.icon
                    color: Theme.primary
                    font.pixelSize: 24
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2

                    Label {
                        Layout.fillWidth: true
                        text: root.title
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                    }

                    Label {
                        Layout.fillWidth: true
                        visible: text !== ""
                        text: root.detail
                        color: Theme.textDim
                        font.pixelSize: 12
                        font.weight: Font.Normal
                    }
                }

                Icon {
                    visible: root.active || root.busy
                    text: root.busy ? "progress_activity" : "check"
                    color: Theme.primary

                    RotationAnimation on rotation {
                        running: root.busy
                        from: 0
                        to: 360
                        duration: 900
                        loops: Animation.Infinite
                        onRunningChanged: {
                            if (!running)
                                target.rotation = 0;
                        }
                    }
                }
            }

            MouseArea {
                anchors.fill: parent
                onClicked: root.clicked()
            }
        }

        Column {
            id: extra

            width: parent.width
        }
    }
}
