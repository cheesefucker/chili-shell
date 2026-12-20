import QtQuick
import qs.components
import qs.services

// A line of text. It is taken by Enter, or when something else is chosen.
FocusScope {
    id: root

    property string now
    property string hint
    // Empty again after it was taken.
    property bool once: false
    signal picked(string next)

    function take(): void {
        const next = field.text.trim();
        if (next === now || once && next === "")
            return;
        picked(next);
        if (once)
            field.text = "";
    }

    implicitHeight: 34
    onNowChanged: {
        if (!field.input.activeFocus)
            field.text = now;
    }
    Component.onDestruction: {
        if (!once)
            take();
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radius
        color: Theme.field
        border.width: 1
        border.color: field.input.activeFocus ? Theme.accent : area.containsMouse ? Theme.text : Theme.edge
    }

    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.IBeamCursor
        onPressed: event => {
            field.input.forceActiveFocus();
            event.accepted = false;
        }
    }

    Field {
        id: field

        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        text: root.now
        placeholder: root.hint
        onAccepted: root.take()
        Keys.onEscapePressed: event => {
            // The first one only gives up the change.
            event.accepted = text !== root.now;
            text = root.now;
        }

        Connections {
            target: field.input

            function onActiveFocusChanged(): void {
                if (!field.input.activeFocus && !root.once)
                    root.take();
            }
        }
    }
}
