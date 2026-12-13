#pragma once
#include <QAbstractListModel>
#include <QJsonArray>
#include <QJsonObject>
#include <QHash>
#include <QSet>
#include <QTimer>

// DedupModel: list of duplicate groups, each expandable to show member
// files. Backed by synso_dedup_groups JSON via EngineBridge.
//
// Checked members are MARKED-FOR-DELETION (the summary bar's
// "已选 N 个待删 · 预计回收 X" contract). Checks are keyed by file id
// and survive reloads/paging; sizes are recorded at check time so the
// summary stays truthful for ids no longer on the loaded page.
//
// reload() is ASYNC (反馈轮4#10): the same-name lens' cold walk is
// hundreds of ms over a real library — on the GUI thread that froze
// every page switch, row click and expansion. The FFI call runs on a
// QtConcurrent worker; results land on the GUI thread via invokeMethod;
// stale generations are dropped; coalesced pending reloads chain.

class DedupModel : public QAbstractListModel {
    Q_OBJECT
    Q_PROPERTY(qint64 totalCount READ totalCount NOTIFY totalCountChanged)
    Q_PROPERTY(int dedupType READ dedupType WRITE setDedupType NOTIFY dedupTypeChanged)
    Q_PROPERTY(int checkedCount READ checkedCount NOTIFY checkedChanged)
    Q_PROPERTY(QString checkedBytesText READ checkedBytesText NOTIFY checkedChanged)
    Q_PROPERTY(bool loading READ loading NOTIFY loadingChanged)
    // 反馈轮14#7:行内复选框的 checked 绑定读 isMemberChecked()(INVOKABLE,
    // 无通知)。单点靠 CheckBox 自身视觉切换蒙混过关;批量全选/取消全选
    // 后绑定不重估 → 框全空着,看着像"没效果"。checkVersion 一变,
    // 绑定重跑,isMemberChecked 拿到新值。
    Q_PROPERTY(int checkVersion READ checkVersion NOTIFY checkVersionChanged)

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
    int checkedCount() const { return m_checked.size(); }
    QString checkedBytesText() const;
    bool loading() const { return m_reloadInFlight; }
    int checkVersion() const { return m_checkVersion; }

    Q_INVOKABLE void toggleExpanded(int row);
    Q_INVOKABLE void reload();
    Q_INVOKABLE bool isMemberChecked(qint64 fileId) const;
    Q_INVOKABLE void setMemberChecked(int groupRow, int memberIdx, bool checked);
    /// 反馈轮12#2:整组一键勾选/取消(取消只影响该组)。
    Q_INVOKABLE void setGroupAllChecked(int groupRow, bool checked);
    /// Deletes every checked id to the OS recycle bin, clears the checks,
    /// reloads, and returns the count actually deleted.
    Q_INVOKABLE int deleteChecked();
    Q_INVOKABLE void clearChecked();

signals:
    void totalCountChanged();
    void dedupTypeChanged();
    void checkedChanged();
    void loadingChanged();
    void checkVersionChanged();

private:
    struct Group {
        qint64 hash;
        QString hashText;   // 反馈轮17#3:FFI 的 16 位十六进制串(内容组)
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
    QHash<qint64, qint64> m_checked;  // file id -> size at check time
    int m_reloadGeneration = 0;        // GUI-thread-only counters
    bool m_reloadInFlight = false;
    bool m_reloadPending = false;
    bool m_retriedEmptyLoad = false;   // 反馈轮17#3:空态补拉只跑一次
    int m_checkVersion = 0;            // 反馈轮14#7:批量勾选视觉同步
};
