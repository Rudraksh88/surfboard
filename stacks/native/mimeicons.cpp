#include "mimeicons.h"
#include <QFileInfo>
#include <QIcon>
#include <QMimeDatabase>

static QMimeType typeFor(const QUrl &uri) {
    const QString path = uri.isLocalFile() ? uri.toLocalFile() : uri.toString();
    static const QMimeDatabase database;
    return database.mimeTypeForFile(QFileInfo(path), QMimeDatabase::MatchExtension);
}

QStringList MimeIcons::candidates(const QUrl &uri, bool directory) const {
    if (directory) return {QStringLiteral("folder"), QStringLiteral("inode-directory")};
    QStringList names;
    const auto type = typeFor(uri);
    if (type.isValid() && !type.isDefault()) {
        names << type.iconName();
        if (!names.contains(type.genericIconName())) names << type.genericIconName();
    }
    // Breeze ships no application-x-generic; unknown binaries read best as a
    // plain document, matching Dolphin's fallback.
    names << QStringLiteral("application-octet-stream") << QStringLiteral("text-x-generic")
          << QStringLiteral("unknown");
    names.removeAll(QString());
    names.removeDuplicates();
    return names;
}

QString MimeIcons::themeIcon(const QUrl &uri, bool directory, const QString &fallback) const {
    for (const auto &name : candidates(uri, directory))
        if (QIcon::hasThemeIcon(name)) return name;
    return fallback;
}

QString MimeIcons::description(const QUrl &uri, bool directory) const {
    static const QMimeDatabase database;
    const auto type = directory ? database.mimeTypeForName(QStringLiteral("inode/directory")) : typeFor(uri);
    QString comment = type.comment();
    if (!comment.isEmpty()) comment[0] = comment[0].toUpper();
    return comment;
}
