import QtQuick
import qs.components
import qs.services

// Calendar, player, load and language models. The panel grows out of the top border.
Rectangle {
    id: root

    required property real topInset
    // The most it may take of the screen.
    required property real room

    readonly property var pages: [
        {
            id: "overview",
            icon: "calendar_month",
            title: Tr.t("Overview"),
            content: overview
        },
        {
            id: "player",
            icon: "queue_music",
            title: Tr.t("Player"),
            content: player
        },
        {
            id: "resources",
            icon: "speed",
            title: Tr.t("Resources"),
            content: resources
        },
        {
            id: "models",
            icon: "neurology",
            title: Tr.t("Models"),
            content: models
        }
    ].filter(page => page.id !== "models" || Tools.llama)
    readonly property int current: Math.max(0, pages.findIndex(page => page.id === Panels.page))

    function turn(step: int): void {
        Panels.page = pages[(current + step + pages.length) % pages.length].id;
    }

    height: Math.min(room, view.y + content.height + 24)
    bottomLeftRadius: 32
    bottomRightRadius: 32
    color: Theme.surface
    focus: true
    Keys.onLeftPressed: turn(-1)
    Keys.onRightPressed: turn(1)
    Keys.onTabPressed: turn(1)
    Keys.onBacktabPressed: turn(-1)

    Behavior on height {
        Motion {
            duration: Theme.durationShort
        }
    }

    Fillet {
        x: -width
        y: root.topInset
        rotation: 270
    }

    Fillet {
        x: parent.width
        y: root.topInset
        rotation: 180
    }

    MouseArea {
        anchors.fill: parent
    }

    Row {
        id: tabs

        x: 24
        y: root.topInset + 10
        width: parent.width - 48
        height: 48
        spacing: 8

        Repeater {
            model: root.pages

            Rectangle {
                id: tab

                required property var modelData
                required property int index
                readonly property bool active: index === root.current

                width: (tabs.width - (root.pages.length - 1) * tabs.spacing) / root.pages.length
                height: tabs.height
                radius: active ? height / 2 : 16
                color: active ? Theme.primary : Theme.surfaceContainer

                Behavior on radius {
                    NumberAnimation {
                        duration: Theme.durationShort
                    }
                }
                Behavior on color {
                    ColorAnimation {
                        duration: Theme.durationShort
                    }
                }

                Row {
                    anchors.centerIn: parent
                    spacing: 8

                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        text: tab.modelData.icon
                        filled: tab.active
                        color: tab.active ? Theme.primaryText : Theme.textDim
                    }

                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        text: tab.modelData.title
                        color: tab.active ? Theme.primaryText : Theme.textDim
                        font.pixelSize: 14
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    onClicked: Panels.page = tab.modelData.id
                }
            }
        }
    }

    Flickable {
        id: view

        x: 24
        y: tabs.y + tabs.height + 14
        width: parent.width - 48
        height: parent.height - y - 24
        contentHeight: content.height
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        Loader {
            id: content

            width: parent.width
            sourceComponent: root.pages[root.current].content
            onLoaded: view.contentY = 0
        }
    }

    Component {
        id: overview

        OverviewPage {}
    }

    Component {
        id: player

        PlayerPage {}
    }

    Component {
        id: resources

        ResourcesPage {}
    }

    Component {
        id: models

        ModelsPage {}
    }
}
