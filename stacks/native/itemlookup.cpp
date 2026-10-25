#include "itemlookup.h"
#include <KIO/StatJob>

ItemLookup::ItemLookup(const QList<QUrl> &urls, Done done, QObject *parent)
    : QObject(parent), m_urls(urls), m_items(urls.size()), m_pending(urls.size()), m_done(std::move(done)) {
    if (urls.isEmpty()) {
        QMetaObject::invokeMethod(this, [this] { answered(-1, nullptr); }, Qt::QueuedConnection);
        return;
    }
    for (qsizetype i = 0; i < urls.size(); ++i) {
        auto *job = KIO::stat(urls.at(i), KIO::StatJob::SourceSide,
            KIO::StatDefaultDetails | KIO::StatMimeType, KIO::HideProgressInfo);
        m_jobs << job;
        connect(job, &KJob::result, this, [this, i, job] { answered(i, job); });
    }
}

void ItemLookup::cancel() {
    m_done = nullptr;
    for (const auto &job : std::as_const(m_jobs))
        if (job) job->kill(KJob::Quietly);
    deleteLater();
}

void ItemLookup::answered(qsizetype index, KJob *job) {
    if (index >= 0) {
        if (job->error()) {
            if (m_error.isEmpty()) m_error = job->errorString();
        } else {
            m_items[index] = KFileItem(static_cast<KIO::StatJob *>(job)->statResult(), m_urls.at(index));
        }
        if (--m_pending > 0) return;
    }
    KFileItemList items;
    for (const auto &item : std::as_const(m_items))
        if (!item.isNull()) items << item;
    if (m_done) m_done(items, m_error);
    m_done = nullptr;
    deleteLater();
}
