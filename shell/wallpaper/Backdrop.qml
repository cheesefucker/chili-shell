import QtQuick
import qs.effects
import qs.services

// What is behind everything: the pepper in its room, or the picture of the user in the colours
// of the screen.
Item {
    id: root

    property bool alive: false
    // From -1 to 1, where the scene looks.
    property point gaze: Qt.point(0, 0)

    function beat(): void {
        pulse.kick(14);
    }

    function hop(way: real): void {
        sway.kick(way * 2.4);
    }

    Loader {
        anchors.fill: parent
        active: Look.scene
        sourceComponent: Marks {
            id: scene

            readonly property vector2d look: Qt.vector2d(across.value, down.value)
            property real time: 8
            readonly property real beat: Math.max(0, pulse.value)
            readonly property real hop: sway.value
            readonly property real grown: Math.max(0, birth.value)

            shader: "scene"
            fill: Theme.accent
            hot: Theme.error
            // One sample for every dot is enough.
            layer.enabled: true
            layer.smooth: false
            layer.textureSize: Qt.size(Math.ceil(width / Theme.dot), Math.ceil(height / Theme.dot))

            Timer {
                interval: 50
                repeat: true
                running: root.alive && root.visible
                onTriggered: scene.time += 0.05
            }
        }
    }

    Spring {
        id: birth

        property bool born: false

        target: born ? 1 : 0
        stiffness: 60
        damping: 10
        precision: 0.002
        Component.onCompleted: born = true
    }

    Spring {
        id: pulse

        stiffness: 120
        damping: 9
    }

    Spring {
        id: sway

        stiffness: 70
        damping: 11
    }

    Spring {
        id: across

        target: root.gaze.x
        stiffness: 40
        damping: 11
        precision: 0.002
    }

    Spring {
        id: down

        target: root.gaze.y
        stiffness: 40
        damping: 11
        precision: 0.002
    }

    Loader {
        anchors.fill: parent
        active: !Look.scene
        sourceComponent: Item {
            Picture {
                id: photo

                anchors.fill: parent
                path: Daemon.wallpaper
                detail: Look.crt ? 1 / Theme.dot : 1
            }

            Loader {
                anchors.fill: parent
                active: Look.crt
                sourceComponent: Cover {
                    picture: photo
                }
            }
        }
    }
}
