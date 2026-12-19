import QtQuick
import Quickshell
import qs.components

// The wallpaper. A new one fades in over the old one.
Item {
    id: root

    required property string path
    property Image front: null

    onPathChanged: next()
    Component.onCompleted: next()

    function next(): void {
        if (path === "")
            return;
        const image = front === first ? second : first;
        image.source = Qt.resolvedUrl(`file://${path.split("/").map(encodeURIComponent).join("/")}`);
        if (image.status === Image.Ready)
            show(image);
    }

    function show(image: Image): void {
        if (image === front)
            return;
        const old = front;
        front = image;
        first.z = image === first ? 1 : 0;
        second.z = image === second ? 1 : 0;
        if (!old) {
            image.opacity = 1;
            return;
        }
        fade.target = image;
        fade.old = old;
        fade.restart();
    }

    Motion {
        id: fade

        property Image old: null

        property: "opacity"
        from: 0
        to: 1
        onFinished: {
            // Frees the memory of the old picture.
            old.source = "";
            old.opacity = 0;
        }
    }

    component Layer: Image {
        anchors.fill: parent
        opacity: 0
        asynchronous: true
        cache: false
        fillMode: Image.PreserveAspectCrop
        sourceSize: Qt.size(root.width * Screen.devicePixelRatio, root.height * Screen.devicePixelRatio)
        onStatusChanged: {
            if (status === Image.Ready && opacity === 0)
                root.show(this);
        }
    }

    Layer {
        id: first
    }

    Layer {
        id: second
    }
}
