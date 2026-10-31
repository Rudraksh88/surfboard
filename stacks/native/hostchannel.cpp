#include "hostchannel.h"
#include <QJsonDocument>
#include <QSocketNotifier>
#include <unistd.h>
#include <cstdio>
#include <csignal>

// Exactly one per process (shell.qml): the constructor sets a process-wide SIGPIPE ignore.
HostChannel::HostChannel(QObject *parent) : QObject(parent) {
    if (!qEnvironmentVariableIsSet("SURFBOARD_STACK_HOST")) return;
    // Losing the host's read end must not kill accepted KIO jobs or clipboard.
    std::signal(SIGPIPE, SIG_IGN);
    // One line is a stack opening; the dock surface's (SURFBOARD_HOST_MAX_LINE)
    // carry every window's task data at once.
    const qsizetype maxLine = qMax(65536, qEnvironmentVariableIntValue("SURFBOARD_HOST_MAX_LINE"));
    auto *reader = new QSocketNotifier(STDIN_FILENO, QSocketNotifier::Read, this);
    connect(reader, &QSocketNotifier::activated, this, [this, reader, maxLine] {
        char bytes[4096];
        const auto size = ::read(STDIN_FILENO, bytes, sizeof(bytes));
        if (size <= 0) { reader->setEnabled(false); emit disconnected(); return; }
        m_buffer.append(bytes, size);
        if (m_buffer.size() > maxLine) {
            reader->setEnabled(false); emit disconnected(); return;
        }
        qsizetype end;
        while ((end = m_buffer.indexOf('\n')) >= 0) {
            const auto document = QJsonDocument::fromJson(m_buffer.left(end));
            m_buffer.remove(0, end + 1);
            if (document.isObject()) emit received(document.object());
        }
    });
}

void HostChannel::send(const QJsonObject &message) {
    if (!qEnvironmentVariableIsSet("SURFBOARD_STACK_HOST")) return;
    const auto line = QJsonDocument(message).toJson(QJsonDocument::Compact) + '\n';
    fwrite(line.constData(), 1, line.size(), stdout);
    fflush(stdout);
}
