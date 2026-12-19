import QtQuick
import QtQuick.Shapes
import qs.services

// Rounds an inner corner between a panel and the border. The filled corner is at the
// bottom right; turn it by 90, 180 or 270 for the bottom left, top left and top right.
Shape {
    id: root

    width: Daemon.frameRounding
    height: width
    preferredRendererType: Shape.CurveRenderer

    ShapePath {
        fillColor: Theme.surface
        strokeColor: "transparent"
        startX: root.width
        startY: 0

        PathLine {
            x: root.width
            y: root.height
        }
        PathLine {
            x: 0
            y: root.height
        }
        PathArc {
            x: root.width
            y: 0
            radiusX: root.width
            radiusY: root.height
            direction: PathArc.Counterclockwise
        }
    }
}
