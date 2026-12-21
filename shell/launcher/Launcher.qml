import QtQuick
import qs.components
import qs.effects
import qs.gestures
import qs.popups
import qs.services

// The laptop launcher, as blocks over a grid that are tied by wires, like the dashboard. The
// search is a narrow block that comes from under the screen, and alone follows the fingers that
// pull it out. When they let it go, the kinds, what was found and a look at what is chosen jump
// out of the middle of them all. It goes only by a click beside its blocks.
Item {
    id: root

    readonly property var names: ({
            all: ["All", "search"],
            apps: ["Apps", "apps"],
            projects: ["Projects", "folder_code"],
            music: ["Music", "music_note"],
            clipboard: ["Clips", "content_paste"],
            emoji: ["Emoji", ""],
            commands: ["Run", "terminal"]
        })
    readonly property bool grid: results.tab === "emoji"
    readonly property Item view: grid ? emoji : rows
    readonly property var chosen: results.list[view.currentIndex] ?? null

    // It is open, or it is pulled out by the fingers, or taken away by them.
    property bool open: false
    property bool pulling: false
    // To the edge of the screen.
    property real room: 0
    // The fingers tug the open launcher up, and it springs back.
    property real tug: 0
    // Everything has gone dark, and it may be taken away.
    readonly property bool gone: !search.seen && !found.seen && !kinds.seen && !glance.seen && canvas.opacity === 0

    // The blocks stand on the grid, a cell and a half apart, as the blocks of the dashboard.
    readonly property real gap: 24
    readonly property real wide: 929
    readonly property real start: Math.round((width - wide) / 32) * 16
    readonly property real lowest: Math.round((height - room - search.size.height) / 16) * 16
    readonly property real floor: lowest - gap
    readonly property point hub: Qt.point(start + wide / 2, (floor - found.size.height + lowest + search.size.height) / 2)
    readonly property var hand: open && sight.hovered ? sight.point.position : null
    readonly property bool taking: Panels.taking && Panels.pulled === "launcher"

    function launch(item: var, alternative: bool): void {
        if (!item)
            return;
        if (!grid)
            rows.currentItem?.hit();
        Panels.close();
        if (alternative && item.alternative)
            item.alternative();
        else
            item.open();
    }

    function move(step: int): void {
        const count = results.list.length;
        if (count > 0)
            view.currentIndex = (view.currentIndex + step + count) % count;
    }

    function switchTab(step: int): void {
        const tabs = results.tabs;
        Panels.tab = tabs[(tabs.indexOf(results.tab) + step + tabs.length) % tabs.length];
    }

    Results {
        id: results

        query: field.text
        onListChanged: {
            rows.currentIndex = 0;
            emoji.currentIndex = 0;
        }
    }

    HoverHandler {
        id: sight
    }

    // The grid under the blocks, while the launcher is open.
    ShaderEffect {
        id: canvas

        readonly property size size: Qt.size(width, height)
        readonly property color back: Theme.surface
        readonly property color ink: Theme.textDim

        anchors.fill: parent
        visible: opacity > 0
        opacity: root.open ? 0.9 : 0
        fragmentShader: Qt.resolvedUrl("../shaders/grid.frag.qsb")

        Behavior on opacity {
            NumberAnimation {
                duration: 280
                easing.type: Easing.OutCubic
            }
        }
    }

    // The kinds are pages, and go with two fingers, over the blocks and over the empty grid alike.
    Leaf {
        id: leaf

        current: Math.max(0, results.tabs.indexOf(results.tab))
        first: 0
        last: results.tabs.length - 1
        onChosen: index => {
            // What the other page knows already has not to be asked for again.
            if (beside.item)
                results.answers = Object.assign({}, beside.item.answers, results.answers);
            Panels.tab = results.tabs[index];
        }
    }

    // A click beside the blocks closes the launcher, and the hand that goes to the side with the
    // button held turns its kinds, one to one with the cursor.
    MouseArea {
        property real from: 0
        property real past: 0
        property real speed: 0
        property real stamp: 0
        property bool swiping: false

        readonly property real gain: leaf.pitch / found.width

        anchors.fill: parent
        enabled: root.open
        onPressed: mouse => {
            from = mouse.x;
            past = mouse.x;
            stamp = Date.now();
            speed = 0;
            swiping = false;
        }
        onPositionChanged: mouse => {
            const now = Date.now();
            if (now > stamp)
                speed = (mouse.x - past) / (now - stamp) * 1000;
            past = mouse.x;
            stamp = now;
            if (!swiping && Math.abs(mouse.x - from) > 12) {
                swiping = true;
                leaf.take();
            }
            if (swiping)
                leaf.move((mouse.x - from) * gain);
        }
        onReleased: {
            if (swiping)
                leaf.release(speed * gain);
            else
                Panels.close();
            swiping = false;
            field.input.forceActiveFocus();
        }
        onCanceled: {
            if (swiping)
                leaf.release(0);
            swiping = false;
        }
    }

    // The fingers that take the launcher away shrink each of its blocks where it stands. Where
    // they may let go, the blocks give way a little deeper, and when the fingers are gone there,
    // they go all the way.
    Spring {
        id: gathering

        readonly property real reach: Math.max(0, (1 - Panels.pull) / (1 - Panels.gone))
        readonly property bool flung: Panels.flung === "launcher"

        target: flung ? 1 : !root.taking ? 0 : reach <= 1 ? 0.4 * reach : 0.6 + 0.6 * (reach - 1)
        stiffness: 900
        damping: 45
        precision: 0.002

        // A launcher that opens again comes out whole, not from where it was gathered.
        onFlungChanged: {
            if (!flung)
                jump(0);
        }
    }

    Repeater {
        model: [found, kinds, glance]

        Trace {
            required property Item modelData

            target: modelData
        }
    }

    Popup {
        id: search

        name: "search"
        parted: false
        edge: "bottom"
        home: Qt.point(root.start, root.lowest)
        size: Qt.size(root.wide, 72)
        bounds: Qt.rect(0, 0, root.width, root.height)
        area: Qt.size(root.width, root.height)
        open: root.open
        closable: false
        pulled: root.pulling ? Panels.pull : -1
        primed: pulled >= 0 && Panels.armed
        knock: Panels.swipeTakes ? 1 : 1.025
        retreats: true
        sag: -root.tug

        Field {
            id: field

            x: 20
            y: 9
            width: parent.width - 40 - kind.width - 16
            implicitHeight: 54
            zoom: 2
            placeholder: "Search"
            onAccepted: root.launch(root.chosen, false)
            Component.onCompleted: input.forceActiveFocus()

            Keys.onPressed: event => {
                const ctrl = event.modifiers & Qt.ControlModifier;
                event.accepted = true;
                if (event.key === Qt.Key_Escape)
                    Panels.close();
                else if (event.key === Qt.Key_Up || ctrl && event.key === Qt.Key_P)
                    root.move(root.grid ? -emoji.columns : -1);
                else if (event.key === Qt.Key_Down || ctrl && event.key === Qt.Key_N)
                    root.move(root.grid ? emoji.columns : 1);
                else if (root.grid && event.key === Qt.Key_Left)
                    root.move(-1);
                else if (root.grid && event.key === Qt.Key_Right)
                    root.move(1);
                else if (event.key === Qt.Key_Tab)
                    root.switchTab(1);
                else if (event.key === Qt.Key_Backtab)
                    root.switchTab(-1);
                else if (ctrl && (event.key === Qt.Key_Return || event.key === Qt.Key_Enter))
                    root.launch(root.chosen, true);
                else if (event.key === Qt.Key_Delete && root.chosen?.remove)
                    root.chosen.remove();
                else
                    event.accepted = false;
            }
        }

        // The kind that is searched, and how much was found.
        Words {
            id: kind

            x: parent.width - width - 24
            height: parent.height
            text: `${root.names[results.tab]?.[0] ?? ""} ${results.list.length}`
            color: Theme.dull
        }
    }

    Slab {
        id: kinds

        name: "kinds"
        order: 2
        home: Qt.point(root.start, root.floor - size.height)
        size: Qt.size(150, results.tabs.length * 44 + 12)

        Kinds {
            anchors.fill: parent
            model: results.tabs.map(name => [name, ...root.names[name]])
            current: results.tab
            place: leaf.value
            onPicked: name => {
                Panels.tab = name;
                field.input.forceActiveFocus();
            }
        }
    }

    Slab {
        id: found

        readonly property real aside: (leaf.current - leaf.value) * width

        name: "found"
        order: 1
        home: Qt.point(root.start + kinds.size.width + root.gap, root.floor - size.height)
        size: Qt.size(535, results.limit * 58 + 12)

        Item {
            anchors.fill: parent
            clip: leaf.busy

            Found {
                id: rows

                x: 6 + found.aside
                y: 6
                visible: !root.grid && count > 0
                width: parent.width - 12
                height: Math.min(count, results.limit) * 58
                clip: count > results.limit
                items: root.grid ? [] : results.list
                onOpened: (item, alternative) => root.launch(item, alternative)
            }

            EmojiGrid {
                id: emoji

                x: 6 + found.aside
                y: 6
                visible: root.grid && count > 0
                width: parent.width - 12
                height: Math.min(Math.floor((parent.height - 12) / cell), Math.ceil(count / columns)) * cell
                model: root.grid ? results.list : []
                onOpened: item => root.launch(item, false)
            }

            // The page that comes or goes beside this one.
            Loader {
                id: beside

                readonly property int way: leaf.value > leaf.current ? 1 : -1
                readonly property string tab: results.tabs[leaf.current + way] ?? ""

                active: leaf.busy && Math.abs(leaf.value - leaf.current) > 0.002 && tab !== ""
                x: found.aside + way * found.width
                width: found.width
                height: parent.height
                sourceComponent: Item {
                    readonly property alias answers: near.answers

                    Results {
                        id: near

                        query: field.text
                        tab: beside.tab
                    }

                    Found {
                        x: 6
                        y: 6
                        visible: near.tab !== "emoji"
                        width: parent.width - 12
                        height: Math.min(count, near.limit) * 58
                        clip: true
                        items: near.tab === "emoji" ? [] : near.list
                    }

                    EmojiGrid {
                        x: 6
                        y: 6
                        visible: near.tab === "emoji"
                        width: parent.width - 12
                        height: Math.min(Math.floor((parent.height - 12) / cell), Math.ceil(count / columns)) * cell
                        model: near.tab === "emoji" ? near.list : []
                    }
                }
            }

            Label {
                x: 20 + found.aside
                height: 64
                visible: results.list.length === 0
                text: "Nothing found"
                color: Theme.textDim
            }
        }
    }

    Slab {
        id: glance

        name: "glance"
        order: 3
        home: Qt.point(found.home.x + found.size.width + root.gap, root.floor - size.height)
        size: Qt.size(root.wide - found.size.width - kinds.size.width - 2 * root.gap, 340)

        Glance {
            anchors.fill: parent
            entry: root.chosen
            sign: root.grid
        }
    }

    // From the search through the blocks. Only while the launcher stands whole: a hand that
    // takes it away cuts them.
    Repeater {
        model: [[search, found], [found, kinds], [found, glance]]

        Wire {
            required property var modelData

            spread: true
            from: modelData[0]
            to: modelData[1]
            bright: to !== null && to.hovered
            light: root.hand
            cut: root.taking || gathering.value > 0
        }
    }

    // A block that jumps out of the middle of them all, and goes dark where it stands.
    component Slab: Popup {
        property int order: 0

        parted: false
        edge: "bottom"
        bounds: Qt.rect(0, 0, root.width, root.height)
        area: Qt.size(root.width, root.height)
        open: root.open
        closable: false
        source: root.hub
        hand: root.hand
        delay: order * 24
        primed: root.taking && Panels.armed
        knock: 1
        gather: gathering.value
        sag: -root.tug
    }
}
