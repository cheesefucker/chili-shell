import QtQuick
import QtQuick.Layouts
import qs.components
import qs.control
import qs.services

ColumnLayout {
    id: root

    spacing: 12

    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    RowLayout {
        Layout.fillWidth: true
        spacing: 12

        Card {
            Layout.fillWidth: false
            Layout.preferredWidth: 180

            ColumnLayout {
                Layout.fillWidth: true
                Layout.topMargin: 40
                spacing: -8

                Digits {
                    text: Time.hours
                    color: Theme.primary
                }

                Digits {
                    text: Time.minutes
                }
            }

            Label {
                Layout.fillWidth: true
                Layout.topMargin: 12
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: Time.fullDate
                color: Theme.textDim
                font.pixelSize: 14
            }
        }

        Calendar {}

        Card {
            id: load

            Layout.fillWidth: false
            Layout.preferredWidth: 150

            Gauge {
                icon: "memory"
                part: (Monitor.cpu?.percent ?? 0) / 100
            }

            Gauge {
                icon: "memory_alt"
                part: Monitor.part(Monitor.memory)
            }

            Gauge {
                visible: Monitor.disks.length > 0
                icon: "hard_drive"
                part: Monitor.part(Monitor.disks[0])
            }
        }
    }

    MediaCard {
        Layout.fillWidth: true
    }

    component Digits: Label {
        Layout.fillWidth: true
        horizontalAlignment: Text.AlignHCenter
        font.family: Daemon.monoFont
        font.pixelSize: 64
        font.weight: Font.Bold
    }

    component Gauge: Ring {
        id: gauge

        property string icon

        Layout.alignment: Qt.AlignHCenter

        Column {
            anchors.centerIn: parent

            Icon {
                anchors.horizontalCenter: parent.horizontalCenter
                text: gauge.icon
                color: Theme.primary
            }

            Label {
                anchors.horizontalCenter: parent.horizontalCenter
                text: `${Math.round(gauge.part * 100)}%`
                font.pixelSize: 14
            }
        }
    }
}
