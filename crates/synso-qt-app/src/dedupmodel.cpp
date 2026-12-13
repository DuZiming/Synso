#include "dedupmodel.h"
#include "engine_bridge.h"
#include "synso_ffi.h"
#include <QJsonDocument>
#include <QDebug>
#include <QtConcurrent/QtConcurrentRun>

static QString fmtBytes(qint64 bytes) {
    double s = static_cast<double>(bytes);
    if (s < 1024) return QString("%1 B").arg(bytes);
    if (s < 1048576) return QString::asprintf("%.1f KB", s / 1024);
    // 反馈轮15#4:MB 区间误用 GB 除数(同 filemodel 的 bug),补 TB 档。
    if (s < 1073741824) return QString::asprintf("%.1f MB", s / 1048576);
    if (s < 1099511627776.0) return QString::asprintf("%.1f GB", s / 1073741824);
    return QString::asprintf("%.1f TB", s / 1099511627776.0);
}

DedupModel::DedupModel(QObject* parent) : QAbstractListModel(parent) {
    QTimer::singleShot(500, this, &DedupModel::reload);
}

void DedupModel::setDedupType(int type) {
    if (m_dedupType == type) return;
    m_dedupType = type;
    m_retriedEmptyLoad = false;   // 换类型重新允许空态补拉
    emit dedupTypeChanged();
    reload();
}

void DedupModel::reload() {
    auto* bridge = EngineBridge::instance();
    if (!bridge) return;
    if (m_reloadInFlight) {
        // A worker is out; remember the request — it chains on landing
        // (and carries the NEWEST dedupType, read at call time).
        m_reloadPending = true;
        return;
    }
    m_reloadInFlight = true;
    emit loadingChanged();

    const int gen = ++m_reloadGeneration;
    const int type = m_dedupType;
    SynsoEngineHandle* handle = bridge->handle();
    (void)QtConcurrent::run([this, gen, type, handle]() {
        char* json = synso_dedup_groups(handle, type, 0, 100);
        QByteArray data(json ? json : "");
        if (json) synso_free_string(json);
        QMetaObject::invokeMethod(
            this,
            [this, gen, data]() {
                m_reloadInFlight = false;
                emit loadingChanged();
                const bool stale = gen != m_reloadGeneration;
                const bool chain = m_reloadPending;
                m_reloadPending = false;
                if (!stale && !data.isEmpty()) parseJson(data);
                if (chain) reload();  // newest request re-runs immediately
            },
            Qt::QueuedConnection);
    });
}

void DedupModel::parseJson(const QByteArray& json) {
    auto doc = QJsonDocument::fromJson(json);
    auto obj = doc.object();

    beginResetModel();
    m_groups.clear();
    m_total = obj["total"].toInteger();

    auto groups = obj["groups"].toArray();
    for (const auto& g : groups) {
        auto go = g.toObject();
        auto members = go["members"].toArray();
        int count = members.size();
        // Content groups carry a per-copy size (wasted = size*(n-1));
        // name groups only the waste figure itself.
        qint64 size = go["size"].toInteger();
        qint64 wasted = go.contains("wasted")
                            ? go["wasted"].toInteger()
                            : size * (count > 0 ? count - 1 : 0);

        Group grp;
        // 反馈轮17#3:内容组哈希现在是 16 位十六进制串(u64 当数字
        // 发会在 qint64 溢出成 0,页面全是 "#0")。
        grp.hash = go["hash"].toInteger();
        grp.hashText = go["hash"].toString();
        grp.name = go["name"].toString();
        grp.sizeText = size > 0 ? fmtBytes(size) : QString();
        grp.memberCount = count;
        grp.wastedText = fmtBytes(wasted);
        grp.members = members;
        m_groups.push_back(grp);
    }
    endResetModel();
    emit totalCountChanged();

    // 反馈轮17#3:库内哈希回退在热索引未暖时"有总数、没成员"(成员
    // 要热索引物化路径)。落地后若空,2.5s 补一拉——引擎这时基本暖
    // 了。只补一次,不给空库(总数 0)留自旋。
    if (m_total > 0 && m_groups.isEmpty() && !m_retriedEmptyLoad) {
        m_retriedEmptyLoad = true;
        QTimer::singleShot(2500, this, &DedupModel::reload);
    }
}

int DedupModel::rowCount(const QModelIndex& parent) const {
    if (parent.isValid()) return 0;
    return m_groups.size();
}

QVariant DedupModel::data(const QModelIndex& index, int role) const {
    if (!index.isValid() || index.row() >= m_groups.size()) return {};
    const Group& g = m_groups[index.row()];

    switch (role) {
    case GroupHashRole:
        // 反馈轮17#3:优先用 FFI 给的十六进制串
        return g.hashText.isEmpty() ? QString::number(g.hash, 16) : g.hashText;
    case GroupNameRole:
        return g.name;
    case GroupSizeTextRole:
        return g.sizeText;
    case GroupCountRole:
        return g.memberCount;
    case GroupWastedRole:
        return g.wastedText;
    case MembersRole:
        return g.members;
    case ExpandedRole:
        return g.expanded;
    }
    return {};
}

void DedupModel::toggleExpanded(int row) {
    if (row < 0 || row >= m_groups.size()) return;
    m_groups[row].expanded = !m_groups[row].expanded;
    emit dataChanged(index(row), index(row), {ExpandedRole});
}

bool DedupModel::isMemberChecked(qint64 fileId) const {
    return m_checked.contains(fileId);
}

void DedupModel::setMemberChecked(int groupRow, int memberIdx, bool checked) {
    if (groupRow < 0 || groupRow >= m_groups.size()) return;
    const auto& members = m_groups[groupRow].members;
    if (memberIdx < 0 || memberIdx >= members.size()) return;
    qint64 id = members[memberIdx].toObject()["id"].toInteger();
    if (checked) {
        m_checked.insert(id, members[memberIdx].toObject()["size"].toInteger());
    } else {
        m_checked.remove(id);
    }
    m_checkVersion++;
    emit checkVersionChanged();
    emit checkedChanged();
}

// 反馈轮12#2:整组一键勾选/取消——展开卡右侧快捷按钮用。
// 勾选收全组成员;取消只清本组的,别组的勾选不受影响。
void DedupModel::setGroupAllChecked(int groupRow, bool checked) {
    if (groupRow < 0 || groupRow >= m_groups.size()) return;
    const auto& members = m_groups[groupRow].members;
    bool changed = false;
    for (int i = 0; i < members.size(); i++) {
        const QJsonObject m = members[i].toObject();
        const qint64 id = m["id"].toInteger();
        if (checked) {
            if (!m_checked.contains(id)) {
                m_checked.insert(id, m["size"].toInteger());
                changed = true;
            }
        } else if (m_checked.remove(id) > 0) {
            changed = true;
        }
    }
    if (changed) {
        // 反馈轮14#7:批量勾选后行内复选框的绑定要重估(见头文件注)。
        m_checkVersion++;
        emit checkVersionChanged();
        emit checkedChanged();
    }
}

int DedupModel::deleteChecked() {
    auto* bridge = EngineBridge::instance();
    if (!bridge || m_checked.isEmpty()) return 0;

    const QList<qint64> ids = m_checked.keys();
    int deleted = bridge->deleteToTrash(ids);

    // An engine error (-1) is NOT success-with-skips: keep the checks
    // (the user's selection survives a transient failure) and report.
    if (deleted < 0) {
        return deleted;
    }

    m_checked.clear();
    m_checkVersion++;
    emit checkVersionChanged();
    emit checkedChanged();
    reload();
    return deleted;
}

void DedupModel::clearChecked() {
    if (m_checked.isEmpty()) return;
    m_checked.clear();
    m_checkVersion++;
    emit checkVersionChanged();
    emit checkedChanged();
}

QString DedupModel::checkedBytesText() const {
    qint64 total = 0;
    for (auto it = m_checked.cbegin(); it != m_checked.cend(); ++it) {
        total += it.value();
    }
    return fmtBytes(total);
}

QHash<int, QByteArray> DedupModel::roleNames() const {
    return {
        {GroupHashRole, "groupHash"},
        {GroupNameRole, "groupName"},
        {GroupSizeTextRole, "groupSizeText"},
        {GroupCountRole, "groupCount"},
        {GroupWastedRole, "groupWastedText"},
        {MembersRole, "members"},
        {ExpandedRole, "expanded"},
    };
}
