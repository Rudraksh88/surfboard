// A tile raster, loaded off the main thread, that keeps showing its last
// image while a new source or size loads: a fitted-size change reloads every
// raster at once, and a blank (or the fallback letter) for that frame read
// as the whole row flashing.
import QtQuick

Image {
    // Something is on screen: the image, or its predecessor during a reload.
    readonly property bool painted: status === Image.Ready || (status === Image.Loading && hadImage)
    property bool hadImage: false
    onStatusChanged: {
        if (status === Image.Ready) hadImage = true;
        else if (status === Image.Error || status === Image.Null) hadImage = false;
    }
    smooth: true
    asynchronous: true
    retainWhileLoading: true
}
