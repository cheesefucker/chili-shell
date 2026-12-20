import QtQuick
import qs.services

// Pushes an open panel back to the edge that it came from.
DragHandler {
    id: root

    required property string panel
    // Up is -1, down is 1.
    required property int way
    property real reach: 320
    property real pushed: 0

    target: null
    xAxis.enabled: false
    dragThreshold: 10
    onActiveTranslationChanged: {
        if (!active || Panels.open !== panel)
            return;
        pushed = Math.max(0, activeTranslation.y * way);
        Panels.drag(panel, Panels.screen, 1 - pushed / reach);
    }
    onActiveChanged: {
        if (active) {
            pushed = 0;
            return;
        }
        if (Panels.pulled !== panel)
            return;
        const speed = centroid.velocity.y * way;
        if (pushed > 140 && speed > -200 || pushed > 24 && speed > 500)
            Panels.close();
        Panels.release();
    }
}
