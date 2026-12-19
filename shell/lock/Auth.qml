import QtQuick
import Quickshell
import Quickshell.Services.Pam
import qs.services

// Checks the password, shared by the lock screens of all outputs.
Scope {
    id: root

    property string buffer: ""
    property string message: ""
    readonly property bool busy: password.active
    signal failed
    signal succeeded

    function reset(): void {
        buffer = "";
        message = "";
        if (password.active)
            password.abort();
    }

    function type(text: string): void {
        if (!busy && buffer.length < 256) {
            buffer += text;
            message = "";
        }
    }

    function erase(everything: bool): void {
        if (!busy)
            buffer = everything ? "" : Array.from(buffer).slice(0, -1).join("");
    }

    function submit(): void {
        if (busy || buffer === "")
            return;
        message = "";
        if (!password.start())
            message = Tr.t("Cannot check the password");
    }

    function fail(text: string): void {
        buffer = "";
        if (message === "")
            message = text;
        failed();
    }

    PamContext {
        id: password

        config: "password"
        configDirectory: Quickshell.shellPath("lock/pam")
        onPamMessage: {
            if (responseRequired)
                respond(root.buffer);
            else if (message !== "")
                root.message = message;
        }
        onCompleted: result => {
            if (result === PamResult.Success) {
                root.reset();
                root.succeeded();
            } else {
                root.fail(result === PamResult.Error ? Tr.t("Cannot check the password") : Tr.t("Wrong password"));
            }
        }
    }

    PamContext {
        id: finger

        property int attempts: 0

        config: "fingerprint"
        configDirectory: Quickshell.shellPath("lock/pam")
        onCompleted: result => {
            if (result === PamResult.Success) {
                root.reset();
                root.succeeded();
            } else if (result !== PamResult.Error && ++attempts < 5) {
                retry.restart();
            }
        }
    }

    Timer {
        id: retry

        interval: 500
        onTriggered: {
            if (Session.locked)
                finger.start();
        }
    }

    Connections {
        target: Session

        function onLockedChanged(): void {
            root.reset();
            finger.attempts = 0;
            if (Session.locked && Daemon.lock.fingerprint)
                finger.start();
            else if (finger.active)
                finger.abort();
        }
    }
}
