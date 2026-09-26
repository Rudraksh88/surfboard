#pragma once
#include <QObject>
#include <QStringList>
#include <QUrl>
#include <QtQml/qqmlregistration.h>

// Theme icon names for stack records, from the shared-mime-info database the
// desktop uses (QMimeDatabase) rather than the adapter's coarse categories.
// Extension matching only: no file reads on the UI thread.
class MimeIcons : public QObject {
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
public:
    explicit MimeIcons(QObject *parent = nullptr) : QObject(parent) {}
    // Ordered candidates: the type's own icon, its generic icon, then a
    // category fallback. Directories resolve to the theme's folder icon.
    Q_INVOKABLE QStringList candidates(const QUrl &uri, bool directory) const;
    // First candidate the current icon theme provides, else `fallback`.
    Q_INVOKABLE QString themeIcon(const QUrl &uri, bool directory, const QString &fallback) const;
    // The type's human-readable name from shared-mime-info ("JPEG image",
    // "Zip archive", "Folder"), capitalised like Dolphin's Type column.
    Q_INVOKABLE QString description(const QUrl &uri, bool directory) const;
};
