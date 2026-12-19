import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// A thick slider with the icon inside, horizontal or vertical.
Item {
    id: root

    property string icon
    property real value: 0
    property bool muted: false
    property bool vertical: false
    property bool interactive: true
    signal moved(real value)
    signal iconClicked

    readonly property real length: vertical ? height : width
    readonly property real thickness: vertical ? width : height
    // The icon always fits into the filled part.
    readonly property real filled: thickness + (length - thickness - 14) * Math.max(0, Math.min(1, value))

    implicitHeight: 44
    implicitWidth: 44
    Layout.fillWidth: !vertical

    Rectangle {
        id: fill

        x: 0
        y: root.vertical ? root.height - height : 0
        width: root.vertical ? root.width : root.filled
        height: root.vertical ? root.filled : root.height
        topLeftRadius: root.vertical ? 5 : 14
        topRightRadius: 5
        bottomLeftRadius: 14
        bottomRightRadius: root.vertical ? 14 : 5
        color: root.muted ? Theme.textDim : Theme.primary
    }

    Rectangle {
        x: root.vertical ? 0 : root.filled + 5
        y: root.vertical ? root.height - root.filled - 9 : 0
        width: root.vertical ? root.width : 4
        height: root.vertical ? 4 : root.height
        radius: 2
        color: fill.color
    }

    Rectangle {
        x: root.vertical ? 0 : root.filled + 14
        y: 0
        width: root.vertical ? root.width : Math.max(0, root.width - x)
        height: root.vertical ? Math.max(0, root.height - root.filled - 14) : root.height
        topLeftRadius: root.vertical ? 14 : 5
        topRightRadius: 14
        bottomLeftRadius: 5
        bottomRightRadius: root.vertical ? 5 : 14
        color: Theme.surfaceContainerHighest
    }

    MouseArea {
        function apply(event: var): void {
            const along = root.vertical ? root.height - event.y : event.x;
            root.moved(Math.max(0, Math.min(1, (along - root.thickness / 2) / (root.length - root.thickness))));
        }

        anchors.fill: parent
        enabled: root.interactive
        preventStealing: true
        onPressed: event => {
            if (root.vertical ? event.y < height - root.thickness : event.x > root.thickness)
                apply(event);
        }
        onPositionChanged: event => apply(event)
        onWheel: event => root.moved(Math.max(0, Math.min(1, root.value + Math.sign(event.angleDelta.y) * 0.05)))
    }

    Icon {
        x: 0
        y: root.height - height
        width: root.thickness
        height: root.thickness
        text: root.icon
        filled: true
        color: Theme.primaryText
        font.pixelSize: 22

        TapHandler {
            enabled: root.interactive
            onTapped: root.iconClicked()
        }
    }
}
