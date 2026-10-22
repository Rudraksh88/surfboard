#pragma once
#include <QDir>
#include <QObject>
#include <QSet>
#include <QThreadPool>
#include <QtQml/qqmlregistration.h>

// Launcher icons drawn once and kept on disk, as previews are. A desktop
// entry's Icon (a theme name or an absolute path) resolves to the file the
// icon theme picks; a PNG of it is cached under a key made of that file's
// path, modification time and size, the size drawn, and the color scheme for
// a theme that recolors its SVGs, drawn as KIconEngine draws it. A .desktop
// edit, an icon theme switch or upgrade, an icon file replaced in place or
// another color scheme resolves to another key; the old entry ages out.
class AppIcons : public QObject {
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
public:
    explicit AppIcons(QObject *parent = nullptr);
    ~AppIcons() override;
    // An image URL for `icon` drawn at `size` px: the cached PNG; until it is
    // written (it is then queued), an absolute icon's own file, and for a
    // theme icon nothing, so the caller shows it through the icon theme.
    // Empty too when the icon resolves to no file.
    Q_INVOKABLE QString source(const QString &icon, int size);
    QString directory() const { return m_dir.path(); }
    // Keep at most `capacity` entries, the least recently used dropped.
    void prune(int capacity);
    // Tests: finish queued drawing and deliver its results.
    bool waitForDone(int msecs = 30000);
private:
    QString resolve(const QString &icon, int size) const;
    void finished(const QString &key, bool written);
    QDir m_dir;
    QThreadPool m_pool;
    QSet<QString> m_pending;
    QSet<QString> m_failed;
    int m_written = 0;
};
