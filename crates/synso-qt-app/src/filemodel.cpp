#include "filemodel.h"
#include "engine_bridge.h"
#include <QDateTime>
#include <QTimer>
#include <QDebug>

FileModel::FileModel(QObject* parent) : QAbstractListModel(parent) {
    // Trash deletions update the hot index synchronously without an
    // engine event — the bridge's filesChanged() is the reload trigger.
    if (auto* bridge = EngineBridge::instance()) {
        QObject::connect(bridge, &EngineBridge::filesChanged,
                         this, &FileModel::reload);
    }
    QTimer::singleShot(200, this, &FileModel::reload);
}

void FileModel::setScopeJson(const QString& json) {
    if (m_scopeJson == json) return;
    m_scopeJson = json;
    emit scopeJsonChanged();
    reload();
}

void FileModel::setQuery(const QString& q) {
    if (m_query == q) return;
    m_query = q;
    emit queryChanged();
    emit searchModeChanged();
    // A fresh search starts at relevance (B2 §10); the user's column
    // pick applied to the previous query, not this one.
    if (m_searchSortKey != -1) {
        m_searchSortKey = -1;
        emit searchSortKeyChanged();
    }
    if (m_searchSortDesc) {
        m_searchSortDesc = false;
        emit searchSortDescChanged();
    }
    // Debounce: reload after 200ms of no typing
    QTimer::singleShot(200, this, &FileModel::reload);
}

void FileModel::setSortKey(int key) {
    if (m_sortKey == key) return;
    m_sortKey = key;
    emit sortKeyChanged();
    reload();
}

void FileModel::setSortDesc(bool desc) {
    if (m_sortDesc == desc) return;
    m_sortDesc = desc;
    emit sortDescChanged();
    reload();
}

void FileModel::setSearchSortKey(int key) {
    if (m_searchSortKey == key) return;
    m_searchSortKey = key;
    emit searchSortKeyChanged();
    reload();
}

void FileModel::setSearchSortDesc(bool desc) {
    if (m_searchSortDesc == desc) return;
    m_searchSortDesc = desc;
    emit searchSortDescChanged();
    reload();
}

void FileModel::reload() {
    auto* bridge = EngineBridge::instance();
    if (!bridge) return;

    if (searchMode()) {
        // 反馈轮5#4: search respects the rail's current category — the
        // scope filters the match set inside the engine.
        auto result = bridge->search(m_query, m_scopeJson, m_searchSortKey,
                                     m_searchSortDesc, 0, 1);
        m_total = result.total;
        bridge->freeBrowseResult(&result);
    } else {
        // Browse mode: use synso_browse
        auto result = bridge->browse(m_scopeJson.toUtf8(), m_sortKey,
                                       m_sortDesc, 0, 1);
        m_total = result.total;
        bridge->freeBrowseResult(&result);
    }

    m_cache.clear();
    m_cacheStart = -1;
    m_visible = PAGE_STEP;  // 反馈轮5#3: fresh view starts at one page

    beginResetModel();
    endResetModel();
    emit totalCountChanged();
}

int FileModel::rowCount(const QModelIndex& parent) const {
    if (parent.isValid()) return 0;
    return static_cast<int>(qMin<qint64>(m_visible, m_total));
}

void FileModel::loadMore() {
    if (m_visible >= m_total) return;  // everything already exposed
    const int oldCount = rowCount({});
    const int newCount = static_cast<int>(
        qMin<qint64>(m_visible + PAGE_STEP, m_total));
    if (newCount <= oldCount) return;
    beginInsertRows(QModelIndex(), oldCount, newCount - 1);
    m_visible = newCount;
    endInsertRows();
}

void FileModel::fetchPage(int offset, int limit) const {
    auto* bridge = EngineBridge::instance();
    if (!bridge) return;

    SynsoBrowseResult result;
    if (searchMode()) {
        result = bridge->search(m_query, m_scopeJson, m_searchSortKey,
                                m_searchSortDesc, offset, limit);
    } else {
        result = bridge->browse(m_scopeJson.toUtf8(), m_sortKey,
                                  m_sortDesc, offset, limit);
    }

    m_cache.clear();
    m_cacheStart = offset;
    m_cache.reserve(result.count);

    for (int i = 0; i < result.count; i++) {
        const SynsoFileItem& it = result.items[i];
        m_cache.push_back(CachedRow{
            it.id,
            QString::fromUtf8(it.name),
            QString::fromUtf8(it.dir_path),
            it.size,
            it.mtime,
            it.ctime,
        });
    }

    bridge->freeBrowseResult(&result);
}

void FileModel::ensureCached(int row) const {
    if (row >= m_cacheStart && row < m_cacheStart + m_cache.size()) return;

    int fetchStart = qMax(0, row - CACHE_ROWS / 4);
    fetchPage(fetchStart, CACHE_ROWS);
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
        return cr.dirPath + "\\" + cr.name;
    case SizeTextRole: {
        // 反馈轮15#4:MB 区间误用 GB 除数(1073741824),1MB~1GB 全显示
        // "0.0 MB"。补 TB 档。
        double s = static_cast<double>(cr.size);
        if (s < 1024) return QString("%1 B").arg(cr.size);
        if (s < 1048576) return QString::asprintf("%.1f KB", s / 1024);
        if (s < 1073741824) return QString::asprintf("%.1f MB", s / 1048576);
        if (s < 1099511627776.0) return QString::asprintf("%.1f GB", s / 1073741824);
        return QString::asprintf("%.1f TB", s / 1099511627776.0);
    }
    case MtimeTextRole: {
        if (cr.mtime <= 0) return "—";
        // 反馈轮18#1:列表列也精确到分钟(原来只有日期)
        return QDateTime::fromSecsSinceEpoch(cr.mtime).toString("yyyy-MM-dd hh:mm");
    }
    case CtimeTextRole: {
        // 反馈轮17#2:创建时间列(系统资料库默认按它倒序)
        if (cr.ctime <= 0) return "—";
        return QDateTime::fromSecsSinceEpoch(cr.ctime).toString("yyyy-MM-dd hh:mm");
    }
    case IdRole:
        return cr.id;
    }
    return {};
}

QVariant FileModel::detailData(int row, const QString& role) {
    if (row < 0 || row >= m_total) return {};
    ensureCached(row);
    int ci = row - m_cacheStart;
    if (ci < 0 || ci >= m_cache.size()) return {};
    const CachedRow& cr = m_cache[ci];

    if (role == "name") return cr.name;
    if (role == "path") return cr.dirPath + "\\" + cr.name;
    if (role == "fileId") return cr.id;
    if (role == "sizeText") {
        // 反馈轮15#4:同 SizeTextRole,MB 除数修正。
        double s = static_cast<double>(cr.size);
        if (s < 1024) return QString("%1 B").arg(cr.size);
        if (s < 1048576) return QString::asprintf("%.1f KB", s / 1024);
        if (s < 1073741824) return QString::asprintf("%.1f MB", s / 1048576);
        if (s < 1099511627776.0) return QString::asprintf("%.1f GB", s / 1073741824);
        return QString::asprintf("%.1f TB", s / 1099511627776.0);
    }
    if (role == "mtimeText") {
        if (cr.mtime <= 0) return "—";
        return QDateTime::fromSecsSinceEpoch(cr.mtime).toString("yyyy-MM-dd hh:mm");
    }
    if (role == "ctimeText") {
        // 反馈轮17#2:详情栏补创建时间
        if (cr.ctime <= 0) return "—";
        return QDateTime::fromSecsSinceEpoch(cr.ctime).toString("yyyy-MM-dd hh:mm");
    }
    if (role == "dirPath") return cr.dirPath;
    return {};
}

QHash<int, QByteArray> FileModel::roleNames() const {
    return {
        {NameRole, "name"},
        {PathRole, "path"},
        {SizeTextRole, "sizeText"},
        {MtimeTextRole, "mtimeText"},
        {CtimeTextRole, "ctimeText"},
        {IdRole, "fileId"},
    };
}
