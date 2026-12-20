import QtQuick
import qs.components
import qs.services

// Whether everything is here, and a key that gets the rest at once.
Part {
    id: root

    readonly property int lacking: Health.lacking.length

    Component.onCompleted: Health.watchers++
    Component.onDestruction: Health.watchers--

    Icon {
        id: sign

        x: 18
        y: 14
        height: 40
        text: !Health.ready || Health.working ? "hourglass_top" : root.lacking > 0 ? "warning" : "check"
        zoom: 2
        color: root.lacking > 0 && !Health.working ? Theme.error : Theme.accent
    }

    Column {
        x: 74
        y: 12
        width: parent.width - x - (all.visible ? all.width + 32 : 18)
        spacing: 2

        Words {
            width: parent.width
            text: !Health.ready ? "Looking" : Health.working ? "Working" : root.lacking > 0 ? `${root.lacking} to look at` : "Everything is here"
            elide: Text.ElideRight
        }

        Label {
            width: parent.width
            text: Health.working ? Health.progress : Health.trouble !== "" ? Health.trouble : root.lacking > 0 ? Health.lacking.map(name => Health.needs[name].title).join(", ") : "Nothing has to be installed"
            textFormat: Text.PlainText
            font.pixelSize: 14
            color: Health.trouble !== "" && !Health.working ? Theme.error : Theme.dull
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
        }
    }

    Button {
        id: all

        anchors.right: parent.right
        anchors.rightMargin: 16
        y: 22
        visible: Health.pacman && Health.packages.length > 0
        enabled: !Health.working
        text: "Install all"
        onClicked: {
            root.waves?.tear(0.5);
            Health.mendAll();
        }
    }
}
