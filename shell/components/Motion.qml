import QtQuick
import qs.services

NumberAnimation {
    duration: Theme.durationLong
    easing.type: Easing.BezierSpline
    easing.bezierCurve: Theme.emphasized
}
