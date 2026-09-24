#pragma once
#include <QObject>
#include <QJsonObject>
#include <QtQml/qqmlregistration.h>

// Private NDJSON pipe to the dock. Standalone launches never read stdin.
class HostChannel : public QObject {
    Q_OBJECT
    QML_ELEMENT
public:
    explicit HostChannel(QObject *parent = nullptr);
    Q_INVOKABLE void send(const QJsonObject &message);
signals:
    void received(const QJsonObject &message);
    void disconnected();
private:
    QByteArray m_buffer;
};
