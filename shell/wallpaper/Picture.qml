import QtQuick
import Quickshell
import qs.services

// The wallpaper. A new one grows over the old one block by block.
Item {
    id: root

    required property string path
    property Image front: null

    // The size of the picture in memory is not known before.
    readonly property bool sized: width > 0 && height > 0

    onPathChanged: next()
    onSizedChanged: {
        if (!front)
            next();
    }
    Component.onCompleted: next()

    function next(): void {
        if (path === "" || !sized)
            return;
        settle();
        const image = front === first ? second : first;
        image.source = Qt.resolvedUrl(`file://${path.split("/").map(encodeURIComponent).join("/")}`);
        if (image.status === Image.Ready)
            show(image);
    }

    // Frees the memory of the old picture.
    function settle(): void {
        growing.stop();
        if (!growing.old)
            return;
        growing.old.source = "";
        growing.old.opacity = 0;
        growing.old = null;
    }

    function show(image: Image): void {
        if (image === front)
            return;
        const old = front;
        front = image;
        first.z = image === first ? 1 : 0;
        second.z = image === second ? 1 : 0;
        image.opacity = 1;
        if (!old)
            return;
        growing.old = old;
        growing.restart();
    }

    NumberAnimation {
        id: growing

        property Image old: null

        target: cover
        property: "progress"
        from: 0
        to: 1
        duration: 1100
        easing.type: Easing.InOutSine
        onFinished: root.settle()
    }

    component Layer: Image {
        anchors.fill: parent
        opacity: 0
        asynchronous: true
        // The lock screen takes the picture that the desktop has already read.
        cache: true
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

    ShaderEffect {
        id: cover

        property real progress: 0
        readonly property size size: Qt.size(width, height)
        readonly property color edge: Theme.accent
        property ShaderEffectSource source: ShaderEffectSource {
            sourceItem: growing.running ? root.front : null
            hideSource: growing.running
        }

        z: 2
        anchors.fill: parent
        visible: growing.running
        fragmentShader: Qt.resolvedUrl("../shaders/reveal.frag.qsb")
    }
}
