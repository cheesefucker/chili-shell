import Quickshell
import Quickshell.Wayland

// Keeps windows away from one edge of the screen.
PanelWindow {
    implicitWidth: 1
    implicitHeight: 1
    color: "transparent"
    mask: Region {}
    WlrLayershell.namespace: "chili-reserve"
}
