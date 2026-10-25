#pragma once
#include <KFileItem>
#include <QList>
#include <QObject>
#include <QPointer>
#include <QUrl>
#include <functional>

class KJob;

// Stats several URLs asynchronously, all at once, and hands back the items
// that still exist, in the order given, once every one has answered: the
// files behind a Grid selection, never a scan of their folder. `cancel` stops
// it without an answer; it deletes itself after answering or cancelling.
class ItemLookup : public QObject {
    Q_OBJECT
public:
    // `error` is the first failure's text, for when no item is left.
    using Done = std::function<void(const KFileItemList &items, const QString &error)>;
    ItemLookup(const QList<QUrl> &urls, Done done, QObject *parent = nullptr);
    void cancel();
private:
    void answered(qsizetype index, KJob *job);
    QList<QUrl> m_urls;
    QList<KFileItem> m_items;
    QList<QPointer<KJob>> m_jobs;
    QString m_error;
    qsizetype m_pending = 0;
    Done m_done;
};
