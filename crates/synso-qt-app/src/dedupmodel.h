#pragma once
#include <QAbstractListModel>
#include <QJsonArray>
#include <QJsonObject>
#include <QTimer>

// DedupModel: list of duplicate groups, each expandable to show member
// files. Backed by synso_dedup_groups JSON via EngineBridge.

class DedupModel : public QAbstractListModel {
    Q_OBJECT
    Q_PROPERTY(qint64 totalCount READ totalCount NOTIFY totalCountChanged)
    Q_PROPERTY(int dedupType READ dedupType WRITE setDedupType NOTIFY dedupTypeChanged)

public:
    enum Roles {
        GroupHashRole = Qt::UserRole + 1,
        GroupNameRole,     // same-name types; empty for content groups
        GroupSizeTextRole,
        GroupCountRole,
        GroupWastedRole,
        MembersRole,      // JSON array of members
        ExpandedRole,
    };

    explicit DedupModel(QObject* parent = nullptr);

    int rowCount(const QModelIndex& parent = {}) const override;
    QVariant data(const QModelIndex& index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    qint64 totalCount() const { return m_total; }
    int dedupType() const { return m_dedupType; }
    void setDedupType(int type);

    Q_INVOKABLE void toggleExpanded(int row);
    Q_INVOKABLE void reload();

signals:
    void totalCountChanged();
    void dedupTypeChanged();

private:
    struct Group {
        qint64 hash;
        QString name;       // same-name group key; empty for content groups
        QString sizeText;
        int memberCount;
        QString wastedText;
        QJsonArray members;
        bool expanded = false;
    };

    void parseJson(const QByteArray& json);

    int m_dedupType = 0;  // 0=content, 1=same-name-same-ext, 2=same-name-diff-ext
    qint64 m_total = 0;
    QVector<Group> m_groups;
};
