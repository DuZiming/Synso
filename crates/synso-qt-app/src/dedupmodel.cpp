#include "dedupmodel.h"
#include "engine_bridge.h"
#include "synso_ffi.h"
#include <QJsonDocument>
#include <QDebug>

static QString fmtBytes(qint64 bytes) {
    double s = static_cast<double>(bytes);
    if (s < 1024) return QString("%1 B").arg(bytes);
    if (s < 1048576) return QString::asprintf("%.1f KB", s / 1024);
    if (s < 1073741824) return QString::asprintf("%.1f MB", s / 1073741824);
    return QString::asprintf("%.1f GB", s / 1073741824);
}

DedupModel::DedupModel(QObject* parent) : QAbstractListModel(parent) {
    QTimer::singleShot(500, this, &DedupModel::reload);
}

void DedupModel::setDedupType(int type) {
    if (m_dedupType == type) return;
    m_dedupType = type;
    emit dedupTypeChanged();
    reload();
}

void DedupModel::reload() {
    auto* bridge = EngineBridge::instance();
    if (!bridge) return;

    // For now, only content-dedup (type 0) has backend support;
    // same-name types are future work (query-time GROUP BY in engine).
    if (m_dedupType != 0) {
        beginResetModel();
        m_groups.clear();
        m_total = 0;
        endResetModel();
        emit totalCountChanged();
        return;
    }

    char* json = synso_dedup_groups(bridge->handle(), 0, 50);
    if (!json) return;

    parseJson(QByteArray(json));
    synso_free_string(json);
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
        qint64 size = go["size"].toInteger();
        qint64 wasted = size * (count - 1);

        Group grp;
        grp.hash = go["hash"].toInteger();
        grp.sizeText = fmtBytes(size);
        grp.memberCount = count;
        grp.wastedText = fmtBytes(wasted);
        grp.members = members;
        m_groups.push_back(grp);
    }
    endResetModel();
    emit totalCountChanged();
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
        return QString::number(g.hash, 16);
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

QHash<int, QByteArray> DedupModel::roleNames() const {
    return {
        {GroupHashRole, "groupHash"},
        {GroupSizeTextRole, "groupSizeText"},
        {GroupCountRole, "groupCount"},
        {GroupWastedRole, "groupWastedText"},
        {MembersRole, "members"},
        {ExpandedRole, "expanded"},
    };
}
