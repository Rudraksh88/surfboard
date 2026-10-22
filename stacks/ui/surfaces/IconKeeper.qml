pragma Singleton
import QtQuick

// The icons the stacks showed lately, kept decoded in the resident helper.
// Fan and Grid destroy their items when they close, and Qt's pixmap cache
// keeps only about 2 MB of images nothing references, which previews share:
// every opening decoded each launcher's icon again, 160 to 390 ms after its
// item appeared. Held here, a reopening finds them in the cache at once.
Item {
    id: keeper
    // At most this many icons (256 px: up to 16 MB), the least recent dropped.
    readonly property int capacity: 64
    // What StackItem's icon decodes at: Qt's pixmap cache keys on the size
    // and the fill mode as well as the source.
    readonly property size sourceSize: Qt.size(256, 256)
    readonly property int fillMode: Image.PreserveAspectFit

    // An icon that loaded; most recent last. Moves keep the delegates (and so
    // the pixmaps) alive, which reassigning an array model would not.
    function keep(source) {
        if (!source) return;
        const text = String(source);
        for (let i = 0; i < held.count; i++) {
            if (held.get(i).icon !== text) continue;
            if (i !== held.count - 1) held.move(i, held.count - 1, 1);
            return;
        }
        held.append({icon: text});
        if (held.count > capacity) held.remove(0, held.count - capacity);
    }

    ListModel { id: held }
    Repeater {
        model: held
        Image {
            required property string icon
            source: icon
            visible: false
            asynchronous: true
            sourceSize: keeper.sourceSize
            fillMode: keeper.fillMode
        }
    }
}
