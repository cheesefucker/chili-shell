import QtQuick
import QtQuick.Shapes
import qs.services

// The pepper, drawn on a 24x24 grid.
Item {
    id: root

    implicitWidth: 28
    implicitHeight: 28

    Shape {
        width: 24
        height: 24
        scale: root.width / 24
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            fillColor: Theme.primary
            strokeColor: "transparent"

            PathSvg {
                path: "M15.5 7.2c3.4-.6 5.2 1.3 4.6 4.3C19 17 13 21.3 4 20.6c-.9-.1-.9-1.1 0-1.3 5.2-1.3 7.6-4.1 8.3-8.3.3-2 1.3-3.5 3.2-3.8z"
            }
        }

        ShapePath {
            fillColor: "transparent"
            strokeColor: Theme.success
            strokeWidth: 2
            capStyle: ShapePath.RoundCap

            PathSvg {
                path: "M16.5 8c-.3-2 .4-3.8 2.3-4.9"
            }
        }
    }
}
