import QtQuick
import QtQuick.Layouts
import Quickshell.Networking
import qs.components
import qs.services

ListPart {
    id: root

    readonly property var device: Networking.devices.values.find(device => device.type === DeviceType.Wifi) ?? null
    property string asking: ""
    property string failed: ""

    title: "Wi-Fi"
    checked: Networking.wifiEnabled
    empty: "No networks nearby"
    onToggled: Networking.wifiEnabled = !Networking.wifiEnabled

    model: (device?.networks.values ?? []).filter(network => network.name !== "").sort((a, b) => b.connected - a.connected || b.known - a.known || b.signalStrength - a.signalStrength)

    // Scanning costs power, so it runs only while the page is open.
    Binding {
        target: root.device
        property: "scannerEnabled"
        value: true
        when: root.device !== null
        restoreMode: Binding.RestoreValue
    }

    delegate: DeviceRow {
        id: row

        required property var modelData
        readonly property bool open: modelData.security === WifiSecurityType.Open

        icon: modelData.signalStrength > 0.66 ? "wifi" : modelData.signalStrength > 0.33 ? "wifi_2_bar" : "wifi_1_bar"
        title: modelData.name
        detail: {
            if (root.failed === modelData.name)
                return "Wrong password?";
            if (modelData.stateChanging)
                return "Connecting";
            return modelData.connected ? "Connected" : "";
        }
        active: modelData.connected
        busy: modelData.stateChanging
        onClicked: {
            root.failed = "";
            if (modelData.connected)
                modelData.disconnect();
            else if (modelData.known || open)
                modelData.connect();
            else
                root.asking = root.asking === modelData.name ? "" : modelData.name;
        }

        Connections {
            target: row.modelData

            function onConnectionFailed(): void {
                root.failed = row.modelData.name;
                root.asking = row.modelData.name;
            }
        }

        extra: Item {
            visible: root.asking === row.modelData.name
            width: parent.width
            height: visible ? 56 : 0

            RowLayout {
                anchors {
                    fill: parent
                    leftMargin: 12
                    rightMargin: 12
                    bottomMargin: 12
                }
                spacing: 8

                Field {
                    id: password

                    Layout.fillWidth: true
                    secret: true
                    placeholder: "Password"
                    onAccepted: {
                        row.modelData.connectWithPsk(text);
                        root.asking = "";
                    }
                    onVisibleChanged: {
                        if (visible)
                            input.forceActiveFocus();
                    }
                }

                Button {
                    icon: "arrow_forward"
                    active: true
                    onClicked: password.accepted()
                }
            }
        }
    }
}
