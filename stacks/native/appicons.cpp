#include "appicons.h"
#include <KCompressionDevice>
#include <KIconColors>
#include <KIconLoader>
#include <KIconTheme>
#include <QBuffer>
#include <QCryptographicHash>
#include <QDateTime>
#include <QFileInfo>
#include <QGuiApplication>
#include <QImageReader>
#include <QImageWriter>
#include <QStandardPaths>
#include <QUrl>
#include <QXmlStreamReader>
#include <QXmlStreamWriter>
#include <memory>
#include <cstdio>
#include <fcntl.h>
#include <sys/stat.h>

namespace {
// About 22 KB each at 256 px.
constexpr int Capacity = 512;

QString cacheDirectory() {
    const auto explicitDirectory = qEnvironmentVariable("SURFBOARD_STACK_ICON_CACHE");
    if (!explicitDirectory.isEmpty()) return explicitDirectory;
    // A preview cache given on the command line (tests, the rig) keeps its
    // icons beside it, as the default ones sit beside the default previews.
    const auto previews = qEnvironmentVariable("SURFBOARD_STACK_CACHE");
    if (!previews.isEmpty())
        return QFileInfo(QDir::cleanPath(previews)).absoluteDir().filePath(QStringLiteral("stack-icons"));
    return QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation)
        + QStringLiteral("/surfboard/stack-icons");
}

// The style sheet KIconLoader writes into a theme's SVGs (protected in
// KIconColors, which KIconLoader is a friend of).
struct SchemeColors : KIconColors {
    using KIconColors::KIconColors;
    QString styleSheet() const { return stylesheet(KIconLoader::DefaultState); }
};

// KIconLoaderPrivate::processSvg: the SVG with its current-color-scheme
// style replaced by the scheme's colors.
QByteArray recolored(const QString &path, const QString &styleSheet) {
    std::unique_ptr<QIODevice> device;
    if (path.endsWith(QLatin1String("svgz"))) device.reset(new KCompressionDevice(path, KCompressionDevice::GZip));
    else device.reset(new QFile(path));
    if (!device->open(QIODevice::ReadOnly)) return {};
    QByteArray contents;
    QBuffer buffer(&contents);
    buffer.open(QIODevice::WriteOnly);
    QXmlStreamReader reader(device.get());
    QXmlStreamWriter writer(&buffer);
    bool found = false;
    while (!reader.atEnd()) {
        reader.readNext();
        if (!found && reader.tokenType() == QXmlStreamReader::StartElement
            && reader.qualifiedName() == QLatin1String("style")
            && reader.attributes().value(QLatin1String("id")) == QLatin1String("current-color-scheme")) {
            writer.writeStartElement(QStringLiteral("style"));
            writer.writeAttributes(reader.attributes());
            writer.writeCharacters(styleSheet);
            writer.writeEndElement();
            while (reader.tokenType() != QXmlStreamReader::EndElement) reader.readNext();
            found = true;
        } else if (reader.tokenType() != QXmlStreamReader::Invalid && !reader.isWhitespace() && !reader.isComment()) {
            writer.writeCurrentToken(reader);
        }
    }
    return contents;
}

// As Qt's Image decodes with a sourceSize: vector icons fill the box, raster
// ones only shrink to fit it. With a style sheet, as KDE draws its themes.
QImage draw(const QString &path, int box, const QString &styleSheet) {
    QBuffer svg;
    QImageReader reader;
    if (styleSheet.isEmpty()) reader.setFileName(path);
    else {
        svg.setData(recolored(path, styleSheet));
        reader.setDevice(&svg);
        reader.setFormat("svg");
    }
    QSize size = reader.size();
    const QByteArray format = reader.format();
    const bool vector = format == "svg" || format == "svgz";
    if (size.isValid() && (vector || size.width() > box || size.height() > box)) {
        size.scale(box, box, Qt::KeepAspectRatio);
        reader.setScaledSize(size);
    }
    return reader.read();
}
}

AppIcons::AppIcons(QObject *parent) : QObject(parent), m_dir(cacheDirectory()) {
    m_pool.setMaxThreadCount(2);
    // Behind the icons on screen, which decode on Qt's own reader thread.
    m_pool.setThreadPriority(QThread::LowPriority);
}

AppIcons::~AppIcons() {
    m_pool.clear();
    m_pool.waitForDone();
}

QString AppIcons::resolve(const QString &icon, int size) const {
    if (QDir::isAbsolutePath(icon)) return QFileInfo(icon).isFile() ? icon : QString();
    return KIconLoader::global()->iconPath(icon, -size, true);
}

QString AppIcons::source(const QString &icon, int size) {
    if (icon.isEmpty() || size <= 0) return {};
    const bool themed = !QDir::isAbsolutePath(icon);
    const QString path = resolve(icon, size);
    const QFileInfo file(path);
    if (path.isEmpty() || !file.isFile()) return {};
    // KIconEngine draws a theme that follows the color scheme with the
    // scheme's colors in its SVGs; another scheme is another key.
    QString styleSheet;
    const auto *theme = KIconLoader::global()->theme();
    if (themed && theme && theme->followsColorScheme()
        && (path.endsWith(QLatin1String("svg")) || path.endsWith(QLatin1String("svgz"))))
        styleSheet = SchemeColors(QGuiApplication::palette()).styleSheet();
    QCryptographicHash hash(QCryptographicHash::Sha1);
    hash.addData(QStringLiteral("1\n%1\n%2\n%3\n%4\n%5")
                     .arg(file.absoluteFilePath())
                     .arg(file.lastModified().toMSecsSinceEpoch())
                     .arg(file.size())
                     .arg(size)
                     .arg(styleSheet)
                     .toUtf8());
    const QString key = QString::fromLatin1(hash.result().toHex());
    const QString cached = m_dir.filePath(key + QStringLiteral(".png"));
    const QFileInfo entry(cached);
    if (entry.isFile()) {
        // Pruning drops the least recently used: mark use at most daily.
        if (entry.lastModified().secsTo(QDateTime::currentDateTime()) > 24 * 3600)
            utimensat(AT_FDCWD, QFile::encodeName(cached).constData(), nullptr, 0);
        return QUrl::fromLocalFile(cached).toString();
    }
    if (!m_pending.contains(key) && !m_failed.contains(key) && m_dir.mkpath(QStringLiteral("."))) {
        m_pending.insert(key);
        const QString temporary = cached + QStringLiteral(".%1.tmp").arg(QCoreApplication::applicationPid());
        m_pool.start([this, key, path, size, styleSheet, cached, temporary] {
            const QImage image = draw(path, size, styleSheet);
            bool written = !image.isNull() && QImageWriter(temporary, "png").write(image);
            // Readers see the whole file or none: rename replaces atomically.
            if (written) written = std::rename(QFile::encodeName(temporary).constData(),
                                               QFile::encodeName(cached).constData()) == 0;
            if (!written) QFile::remove(temporary);
            QMetaObject::invokeMethod(this, [this, key, written] { finished(key, written); }, Qt::QueuedConnection);
        });
    }
    // Until then a theme icon shows as KIconEngine draws it (the caller's
    // fallback), a file as itself.
    return themed ? QString() : QUrl::fromLocalFile(path).toString();
}

void AppIcons::finished(const QString &key, bool written) {
    m_pending.remove(key);
    if (!written) m_failed.insert(key); // not again in this helper's life
    else if (m_written++ % 64 == 0) prune(Capacity);
}

void AppIcons::prune(int capacity) {
    const auto entries = m_dir.entryInfoList({QStringLiteral("*.png")}, QDir::Files, QDir::Time);
    for (qsizetype i = capacity; i < entries.size(); ++i) QFile::remove(entries.at(i).absoluteFilePath());
    // Temporaries a killed helper left behind.
    const auto now = QDateTime::currentDateTime();
    for (const auto &entry : m_dir.entryInfoList({QStringLiteral("*.tmp")}, QDir::Files))
        if (entry.lastModified().secsTo(now) > 3600) QFile::remove(entry.absoluteFilePath());
}

bool AppIcons::waitForDone(int msecs) {
    const bool done = m_pool.waitForDone(msecs);
    QCoreApplication::sendPostedEvents(this);
    return done;
}
