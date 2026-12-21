#pragma once
#include <QAbstractListModel>
#include <QString>
#include <QVector>
#include <QTimer>
#include "synso_ffi.h"
#include "engine_bridge.h"

// FileModel: virtual-scrolling list model backed by the Rust engine
// via EngineBridge. Batch-caches 200 rows per FFI call; scrolling within
// the cache is pure-memory (Spike validated smooth at 1.34M files).
//
// 反馈轮21#3 — live updates. The filesystem watcher is on, so files land,
// change and leave while the app runs. Browse mode keeps the row → id
// sequence (m_ids) and reconciles it against a fresh id read on every
// change notification, emitting only what differs (rowsRemoved /
// rowsInserted / dataChanged) — the delegate pool, the selection and the
// scroll position survive. A full modelReset happens only for a real
// view change (scope / sort / query). Search mode still resets (the match
// set is recomputed whole), debounced so churn cannot reset in a loop.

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
    // 反馈轮22:行 → 文件 id 的对应关系的版本号。重置之后 id 序列要等一次
    // 异步读取才落地,在那之前 idAt() 恒为 0——它不是角色、落地时也没有
    // 结构信号,依赖它的绑定无从得知该重算。序列每次被读取收编就 +1。
    Q_PROPERTY(int idVersion READ idVersion NOTIFY idVersionChanged)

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
    int idVersion() const { return m_idVersion; }

    // Detail data for the right panel (current selection)
    Q_INVOKABLE QVariant detailData(int row, const QString& role);
    // Public reload: the quick window refreshes its recent-entries list
    // on each summon (its initial 200ms reload races the engine open).
    Q_INVOKABLE void reload();
    // 反馈轮5#3:分页——rowCount 只暴露已加载的行(每步 200),QML 触底
    // 调 loadMore() 追加下一页;totalCount 仍是全量(标签用)。
    Q_INVOKABLE void loadMore();
    // 反馈轮21#3:某一行当前的文件 id(瀑布流按 id 记住卡片宽高比,
    // 别处增删行时已加载的卡片不串位)。0 = 尚未确认(冷启动窗口期)。
    Q_INVOKABLE qint64 idAt(int row) const;
    // 实时刷新至今增删过的行数(冒烟验证用)。
    qint64 liveAppliedCount() const { return m_liveApplied; }

signals:
    void totalCountChanged();
    void scopeJsonChanged();
    void queryChanged();
    void searchModeChanged();
    void sortKeyChanged();
    void sortDescChanged();
    void searchSortKeyChanged();
    void searchSortDescChanged();
    void idVersionChanged();

private:
    void ensureCached(int row) const;
    void fetchPage(int offset, int limit) const;

    // Live refresh (browse mode unless noted).
    void onFilesChanged();                                   // bridge notification
    void scheduleLive(int delayMs);                          // trailing debounce
    void liveTick();                                         // fires the async id read
    void onIdsRead(int ticket, const EngineBridge::IdsRead& read);
    void applyLiveRead(const EngineBridge::IdsRead& read);   // minimal-diff reconcile
    void reloadSearch();                                     // search mode: debounced reset
    QString viewKey() const;                                 // scope + query + sort, one string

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

    // ── Live refresh state ──
    // Row → file id for [0, rowCount) in browse mode; empty right after a
    // reset until the first id read lands (rows still resolve positionally).
    QVector<qint64> m_ids;
    int m_idVersion = 0;            // bumped + signalled whenever a read adopts m_ids
    // Index stamps of the last applied id read: the next poll answers
    // "unchanged" for free while they match. -1 = no stamp (always read).
    qint64 m_stampEpoch = -1;
    qint64 m_stampOrder = -1;
    // The in-flight read's ticket (0 = none). One read out at a time.
    int m_liveTicket = 0;
    bool m_liveAgain = false;      // a notification arrived mid-read
    int m_liveDelay = kLiveBaseMs; // poll delay (backoff for re-sorting sorts)
    int m_searchDelay = kSearchBaseMs;
    int m_coldRetries = 0;
    // The view the current rows belong to, and whether an id read has
    // been adopted for it — a reload() for the same view with the same
    // total and an adopted sequence has nothing a reset would change.
    QString m_viewKey;
    bool m_adopted = false;
    qint64 m_liveApplied = 0;
    QTimer m_liveTimer;            // single-shot
    QTimer m_searchTimer;          // single-shot

    // Batch cache (200 rows per FFI call)
    static constexpr int CACHE_ROWS = 200;
    static constexpr int PAGE_STEP = 200;

    // Live refresh pacing. The bridge already throttles change
    // notifications to one per ≥600ms; the base delay only lets a burst
    // coalesce. A size/mtime sort re-sorts on every content rewrite, so
    // repeated re-sorts that move no row back off up to the cap.
    static constexpr int kLiveBaseMs = 120;
    static constexpr int kLiveMaxMs = 2400;
    // Search mode resets the whole model; under churn, space the resets out.
    static constexpr int kSearchBaseMs = 1500;
    static constexpr int kSearchMaxMs = 9000;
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
