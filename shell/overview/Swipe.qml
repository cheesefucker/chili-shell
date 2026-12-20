import QtQuick

// The hand turns the room to the next workspaces.
DragHandler {
    required property var scene

    target: null
    yAxis.enabled: false
    onActiveChanged: active ? scene.begin() : scene.end()
    onActiveTranslationChanged: {
        if (active)
            scene.move(activeTranslation.x);
    }
}
