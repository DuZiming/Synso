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

public:
    enum Roles {
        NameRole = Qt::UserRole + 1,
        PathRole,
        SizeTextRole,
        MtimeTextRole,
        IdRole,
    };

    explicit FileModel(QObject* parent = nullptr);

    int rowCount(const QModelIndex& parent = {}) const override;
    QVariant data(const QModelIndex& index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    qint64 totalCount() const { return m_total; }
    QString scopeJson() const { return m_scopeJson; }
    void setScopeJson(const QString& json);

signals:
    void totalCountChanged();
    void scopeJsonChanged();

private:
    void reload();
    void ensureCached(int row) const;

    QString m_scopeJson = "{\"kind\":\"all\"}";
    int m_sortKey = 1; // Path
    bool m_sortDesc = false;
    qint64 m_total = 0;

    // Batch cache (200 rows per FFI call)
    static constexpr int CACHE_ROWS = 200;
    struct CachedRow {
        qint64 id;
        QString name;
        QString dirPath;
        qint64 size;
        qint64 mtime;
    };
    mutable QVector<CachedRow> m_cache;
    mutable int m_cacheStart = -1;
};
