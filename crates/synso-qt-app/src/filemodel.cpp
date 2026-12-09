#include "filemodel.h"
#include "engine_bridge.h"
#include <QDateTime>
#include <QDebug>

FileModel::FileModel(QObject* parent) : QAbstractListModel(parent) {
    // Load initial data after the event loop starts (engine may still
    // be warming the hot index — the browse call handles that).
    QTimer::singleShot(200, this, &FileModel::reload);
}

void FileModel::setScopeJson(const QString& json) {
    if (m_scopeJson == json) return;
    m_scopeJson = json;
    emit scopeJsonChanged();
    reload();
}

void FileModel::reload() {
    auto* bridge = EngineBridge::instance();
    if (!bridge) return;

    auto result = bridge->browse(m_scopeJson.toUtf8(), m_sortKey,
                                  m_sortDesc, 0, 1);
    m_total = result.total;
    bridge->freeBrowseResult(&result);

    m_cache.clear();
    m_cacheStart = -1;

    beginResetModel();
    endResetModel();
    emit totalCountChanged();
}

int FileModel::rowCount(const QModelIndex& parent) const {
    if (parent.isValid()) return 0;
    return static_cast<int>(qMin<qint64>(m_total, 2000000));
}

void FileModel::ensureCached(int row) const {
    if (row >= m_cacheStart && row < m_cacheStart + m_cache.size()) return;

    auto* bridge = EngineBridge::instance();
    if (!bridge) return;

    int fetchStart = qMax(0, row - CACHE_ROWS / 4);
    auto result = bridge->browse(m_scopeJson.toUtf8(), m_sortKey,
                                  m_sortDesc, fetchStart, CACHE_ROWS);

    m_cache.clear();
    m_cacheStart = fetchStart;
    m_cache.reserve(result.count);

    for (int i = 0; i < result.count; i++) {
        const SynsoFileItem& it = result.items[i];
        m_cache.push_back(CachedRow{
            it.id,
            QString::fromUtf8(it.name),
            QString::fromUtf8(it.dir_path),
            it.size,
            it.mtime,
        });
    }

    bridge->freeBrowseResult(&result);
}

QVariant FileModel::data(const QModelIndex& index, int role) const {
    if (!index.isValid() || index.row() >= m_total) return {};

    ensureCached(index.row());

    int ci = index.row() - m_cacheStart;
    if (ci < 0 || ci >= m_cache.size()) return {};
    const CachedRow& cr = m_cache[ci];

    switch (role) {
    case NameRole:
        return cr.name;
    case PathRole:
        return cr.dirPath + "/" + cr.name;
    case SizeTextRole: {
        double s = static_cast<double>(cr.size);
        if (s < 1024) return QString("%1 B").arg(cr.size);
        if (s < 1048576) return QString::asprintf("%.1f KB", s / 1024);
        if (s < 1073741824) return QString::asprintf("%.1f MB", s / 1048576);
        return QString::asprintf("%.1f GB", s / 1073741824);
    }
    case MtimeTextRole: {
        if (cr.mtime <= 0) return "—";
        return QDateTime::fromSecsSinceEpoch(cr.mtime).toString("yyyy-MM-dd");
    }
    case IdRole:
        return cr.id;
    }
    return {};
}

QHash<int, QByteArray> FileModel::roleNames() const {
    return {
        {NameRole, "name"},
        {PathRole, "path"},
        {SizeTextRole, "sizeText"},
        {MtimeTextRole, "mtimeText"},
        {IdRole, "fileId"},
    };
}
