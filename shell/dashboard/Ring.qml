import QtQuick
import QtQuick.Shapes
import qs.components
import qs.services

// A share of the whole as an arc around the content.
Item {
    id: root

    property real part: 0
    property real thickness: 7
    property color color: part > 0.9 ? Theme.error : Theme.primary
    property real shown: Math.max(0, Math.min(1, part))

    implicitWidth: 92
    implicitHeight: 92

    Behavior on shown {
        Motion {}
    }

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer

        Arc {
            strokeColor: Theme.surfaceContainerHighest
            share: 1
        }

        Arc {
            // Without a dot at zero.
            strokeColor: root.shown < 0.005 ? "transparent" : root.color
            share: root.shown
        }
    }

    component Arc: ShapePath {
        id: arc

        property real share

        strokeWidth: root.thickness
        fillColor: "transparent"
        capStyle: ShapePath.RoundCap

        PathAngleArc {
            centerX: root.width / 2
            centerY: root.height / 2
            radiusX: (root.width - root.thickness) / 2
            radiusY: radiusX
            startAngle: 135
            sweepAngle: 270 * arc.share
        }
    }
}
