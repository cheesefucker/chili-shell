import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

ColumnLayout {
    id: root

    spacing: 12

    Component.onCompleted: Monitor.watchers++
    Component.onDestruction: Monitor.watchers--

    RowLayout {
        Layout.fillWidth: true
        spacing: 12
        uniformCellSizes: true

        ProcessorCard {
            icon: "memory"
            title: Tr.t("Processor")
            processor: Monitor.cpu
        }

        ProcessorCard {
            visible: Monitor.gpu !== null
            icon: "developer_board"
            title: Tr.t("Graphics")
            processor: Monitor.gpu
        }
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 12
        uniformCellSizes: true

        Card {
            icon: "memory_alt"
            title: Tr.t("Memory")

            Ring {
                Layout.alignment: Qt.AlignHCenter
                implicitWidth: 104
                implicitHeight: 104
                part: Monitor.part(Monitor.memory)

                Label {
                    anchors.centerIn: parent
                    text: `${Math.round(Monitor.part(Monitor.memory) * 100)}%`
                    font.pixelSize: 22
                }
            }

            Label {
                Layout.alignment: Qt.AlignHCenter
                text: `${Monitor.size(Monitor.memory?.used ?? 0)} / ${Monitor.size(Monitor.memory?.total ?? 0)}`
                color: Theme.textDim
                font.pixelSize: 13
            }
        }

        Card {
            icon: "hard_drive"
            title: Tr.t("Disks")
            spacing: 14

            Repeater {
                model: Monitor.disks.slice(0, 3)

                Meter {
                    required property var modelData

                    title: modelData.path
                    detail: `${Monitor.size(modelData.used)} / ${Monitor.size(modelData.total)}`
                    part: Monitor.part(modelData)
                }
            }
        }

        Card {
            icon: "swap_vert"
            title: Tr.t("Network")

            History {
                values: Monitor.traffic
                length: Monitor.historyLength
                floor: 10240
            }

            Stat {
                icon: "download"
                text: Monitor.size(Monitor.network?.received ?? 0) + Tr.t("/s")
                accent: Theme.primary
            }

            Stat {
                icon: "upload"
                text: Monitor.size(Monitor.network?.sent ?? 0) + Tr.t("/s")
                accent: Theme.primary
            }
        }
    }

    Card {
        visible: SystemStatus.hasBattery
        icon: SystemStatus.batteryIcon
        title: Tr.t("Battery")
        detail: `${SystemStatus.charging ? `${Tr.t("Charging")} · ` : ""}${SystemStatus.batteryPercent}%`

        Meter {
            part: SystemStatus.batteryPercent / 100
            warning: SystemStatus.batteryLow
        }
    }

    component ProcessorCard: Card {
        id: card

        property var processor: null
        readonly property int degrees: processor?.temperature ?? 0

        RowLayout {
            Layout.fillWidth: true
            spacing: 18

            Ring {
                part: (card.processor?.percent ?? 0) / 100

                Label {
                    anchors.centerIn: parent
                    text: `${card.processor?.percent ?? 0}%`
                    font.pixelSize: 20
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    Layout.fillWidth: true
                    text: card.processor?.name ?? ""
                    color: Theme.textDim
                    font.pixelSize: 13
                    elide: Text.ElideRight
                }

                Meter {
                    visible: card.degrees > 0
                    title: Tr.t("Temperature")
                    detail: `${card.degrees}°`
                    part: card.degrees / 100
                }

                Meter {
                    visible: !!card.processor?.memory
                    title: "VRAM"
                    detail: `${Monitor.size(card.processor?.memory?.used ?? 0)} / ${Monitor.size(card.processor?.memory?.total ?? 0)}`
                    part: Monitor.part(card.processor?.memory)
                }
            }
        }
    }
}
