#pragma once
#include <QAbstractListModel>
#include <QString>
#include <QTimer>
#include "synso_ffi.h"

// FileModel: virtual-scrolling list model backed by the Rust engine
// via EngineBridge. Batch-caches 200 rows per FFI call; scrolling within
// the cache is pure-memory (Spike validated smooth at 1.34M files).

class FileModel : public QAbstractListModel {
    Q_OBJECT
    Q_PROPERTY(qint64 totalCount READ totalCount NOTIFY totalCountChanged)
    Q_PROPERTY(QString scopeJson READ scopeJson WRITE setScopeJson NOTIFY scopeJsonChanged)
    Q_PROPERTY(QString query READ query WRITE setQuery NOTIFY queryChanged)
    Q_PROPERTY(bool searchMode READ searchMode NOTIFY searchModeChanged)
    // Sort axis for BROWSE mode: 0=Name 1=Path 2=Size 3=Mtime 4=Ctime
    // (the FFI's mapping). Writing either property reloads.
    Q_PROPERTY(int sortKey READ sortKey WRITE setSortKey NOTIFY sortKeyChanged)
    Q_PROPERTY(bool sortDesc READ sortDesc WRITE setSortDesc NOTIFY sortDescChanged)
    // Sort axis for SEARCH mode: -1 = relevance (default), 0..4 as above.
    // Entering a new search resets to relevance (B2 §10).
    Q_PROPERTY(int searchSortKey READ searchSortKey WRITE setSearchSortKey NOTIFY searchSortKeyChanged)
    Q_PROPERTY(bool searchSortDesc READ searchSortDesc WRITE setSearchSortDesc NOTIFY searchSortDescChanged)

public:
    enum Roles {
        NameRole = Qt::UserRole + 1,
        PathRole,
        SizeTextRole,
        MtimeTextRole,
        CtimeTextRole,
        IdRole,
    };

    explicit FileModel(QObject* parent = nullptr);

    int rowCount(const QModelIndex& parent = {}) const override;
    QVariant data(const QModelIndex& index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    qint64 totalCount() const { return m_total; }
    QString scopeJson() const { return m_scopeJson; }
    void setScopeJson(const QString& json);
    QString query() const { return m_query; }
    void setQuery(const QString& q);
    bool searchMode() const { return !m_query.trimmed().isEmpty(); }
    int sortKey() const { return m_sortKey; }
    void setSortKey(int key);
    bool sortDesc() const { return m_sortDesc; }
    void setSortDesc(bool desc);
    int searchSortKey() const { return m_searchSortKey; }
    void setSearchSortKey(int key);
    bool searchSortDesc() const { return m_searchSortDesc; }
    void setSearchSortDesc(bool desc);

    // Detail data for the right panel (current selection)
    Q_INVOKABLE QVariant detailData(int row, const QString& role);
    // Public reload: the quick window refreshes its recent-entries list
    // on each summon (its initial 200ms reload races the engine open).
    Q_INVOKABLE void reload();
    // 反馈轮5#3:分页——rowCount 只暴露已加载的行(每步 200),QML 触底
    // 调 loadMore() 追加下一页;totalCount 仍是全量(标签用)。
    Q_INVOKABLE void loadMore();

signals:
    void totalCountChanged();
    void scopeJsonChanged();
    void queryChanged();
    void searchModeChanged();
    void sortKeyChanged();
    void sortDescChanged();
    void searchSortKeyChanged();
    void searchSortDescChanged();

private:
    void ensureCached(int row) const;
    void fetchPage(int offset, int limit) const;

    QString m_scopeJson = "{\"kind\":\"all\"}";
    QString m_query;
    // 反馈轮17#2:默认创建时间倒序(用户要看"哪些是最新来的";
    // 4 = Ctime,3 = Mtime)。
    int m_sortKey = 4;
    bool m_sortDesc = true;
    int m_searchSortKey = -1; // relevance
    bool m_searchSortDesc = false;
    qint64 m_total = 0;
    int m_visible = 200;  // rows exposed to the view (grows via loadMore)

    // Batch cache (200 rows per FFI call)
    static constexpr int CACHE_ROWS = 200;
    static constexpr int PAGE_STEP = 200;
    struct CachedRow {
        qint64 id;
        QString name;
        QString dirPath;
        qint64 size;
        qint64 mtime;
        qint64 ctime;
    };
    mutable QVector<CachedRow> m_cache;
    mutable int m_cacheStart = -1;
};
