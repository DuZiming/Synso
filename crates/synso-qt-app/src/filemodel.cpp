#include "filemodel.h"
#include "engine_bridge.h"
#include <QDateTime>
#include <QHash>
#include <QTimer>
#include <QDebug>

namespace {
// 与 engine_bridge.cpp 同一开关(SYNSO_DEBUG_LOG)
bool verboseLog()
{
    static const bool on = qEnvironmentVariableIsSet("SYNSO_DEBUG_LOG");
    return on;
}
}  // namespace

FileModel::FileModel(QObject* parent) : QAbstractListModel(parent) {
    // filesChanged() now carries BOTH trash deletions (the hot index
    // updates synchronously with no engine event) and the filesystem
    // watcher's change batches (反馈轮21#1/#3 — the Qt app never started
    // the watcher, and dropped the event even when it arrived).
    if (auto* bridge = EngineBridge::instance()) {
        QObject::connect(bridge, &EngineBridge::filesChanged,
                         this, &FileModel::onFilesChanged);
        QObject::connect(bridge, &EngineBridge::idsReadReady,
                         this, &FileModel::onIdsRead);
    }
    m_liveTimer.setSingleShot(true);
    connect(&m_liveTimer, &QTimer::timeout, this, &FileModel::liveTick);
    m_searchTimer.setSingleShot(true);
    connect(&m_searchTimer, &QTimer::timeout, this, &FileModel::reloadSearch);
    QTimer::singleShot(200, this, &FileModel::reload);
}

// ── 反馈轮21#3:实时刷新 ──

void FileModel::onFilesChanged() {
    if (searchMode()) {
        // 搜索的匹配集每次整体重算,只能 reset;风暴下按首个事件起算、
        // 不重启定时器(重启会被连发事件无限推迟),并逐次退避。
        if (!m_searchTimer.isActive()) m_searchTimer.start(m_searchDelay);
        return;
    }
    if (m_liveTicket != 0) {
        // A read is out: its result predates this change — poll again
        // the moment it lands.
        m_liveAgain = true;
        return;
    }
    scheduleLive(m_liveDelay);
}

void FileModel::scheduleLive(int delayMs) {
    if (!m_liveTimer.isActive()) m_liveTimer.start(qMax(0, delayMs));
}

void FileModel::liveTick() {
    auto* bridge = EngineBridge::instance();
    if (!bridge || searchMode() || m_liveTicket != 0) return;
    m_liveTicket = bridge->browseIdsAsync(m_scopeJson, m_sortKey, m_sortDesc,
                                          0, m_visible, /*mode*/ 2,
                                          m_stampEpoch, m_stampOrder);
}

void FileModel::onIdsRead(int ticket, const EngineBridge::IdsRead& read) {
    // Another model's read, or one issued for a view that has since been
    // reset (reload() clears the ticket): not ours any more.
    if (ticket != m_liveTicket) return;
    m_liveTicket = 0;
    if (searchMode()) { m_liveAgain = false; return; }

    if (!read.valid) {
        // "Unchanged since the stamps" — free. One special case: right
        // after a reset there is no stamp, and a cold (not yet loaded)
        // index still carries stamp 0, so the poll reads as unchanged.
        // Retry until the index warms up.
        if (m_ids.isEmpty() && ++m_coldRetries < 60) {
            m_liveTimer.start(400);
            return;
        }
    } else {
        m_coldRetries = 0;
        applyLiveRead(read);
    }
    if (m_liveAgain) {
        m_liveAgain = false;
        scheduleLive(m_liveDelay);
    }
}

void FileModel::applyLiveRead(const EngineBridge::IdsRead& read) {
    const int R0 = rowCount();
    const int cover = static_cast<int>(read.ids.size());
    // Rows that should be exposed after this read.
    const int target = static_cast<int>(qMin<qint64>(m_visible, read.total));
    const qint64 oldTotal = m_total;
    bool structureChanged = false;
    qint64 touched = 0;

    // The rows this read speaks for: normally min(m_visible, total), but
    // fewer when the exposed range grew while the read was out (loadMore)
    // or past the engine's 100k-id clamp — then only that prefix is
    // reconciled and the rows beyond keep the ids they have.
    const bool coversAll = static_cast<qint64>(cover) >= qMin<qint64>(m_visible, read.total);

    if (m_adopted && cover > 0 && m_ids.size() >= cover) {
        // ── Known sequence: align by FILE ID, never by position. ──
        // A file landing at the top pushes every row down by one inside
        // the fixed-size window; comparing old/new positions (a common
        // suffix) cannot see that and replaces the whole window — a reset
        // in all but name. Walking both sequences with an id → new-row
        // map yields the real edit: the landed rows inserted, the rows
        // that fell out of the window removed, everything else untouched.
        // Every begin/end pair here brackets exactly the change made to
        // m_ids, and rowCount() IS m_ids.size() while the ids are known.
        QHash<qint64, int> newPos;
        newPos.reserve(cover * 2);
        for (int k = 0; k < cover; ++k) newPos.insert(read.ids[k], k);

        int oldPos = 0;   // cursor in the old covered range
        int j = 0;        // cursor in the new sequence
        int row = 0;      // model row of m_ids' current old row (rows before it are final)
        while (oldPos < cover && j < cover) {
            const qint64 oldId = m_ids[row];
            if (oldId == read.ids[j]) {
                ++oldPos; ++j; ++row;
                continue;
            }
            const auto it = newPos.constFind(oldId);
            if (it != newPos.constEnd() && it.value() > j) {
                // This old row sits further down the new sequence: the new
                // rows in front of it just landed — insert them here.
                const int n = it.value() - j;
                beginInsertRows(QModelIndex(), row, row + n - 1);
                for (int k = 0; k < n; ++k) m_ids.insert(row + k, read.ids[j + k]);
                endInsertRows();
                j += n;
                row += n;
                touched += n;
                structureChanged = true;
                continue;
            }
            // Not in the new sequence ahead of us (deleted, or moved up —
            // where it is inserted as a new row): remove this run of gone rows.
            int n = 0;
            while (oldPos + n < cover) {
                const qint64 gone = m_ids[row + n];
                if (gone == read.ids[j]) break;
                const auto g = newPos.constFind(gone);
                if (g != newPos.constEnd() && g.value() > j) break;
                ++n;
            }
            beginRemoveRows(QModelIndex(), row, row + n - 1);
            m_ids.remove(row, n);
            endRemoveRows();
            oldPos += n;
            touched += n;
            structureChanged = true;
        }
        if (oldPos < cover) {
            // Old rows the new window no longer covers (pushed out of it).
            const int n = cover - oldPos;
            beginRemoveRows(QModelIndex(), row, row + n - 1);
            m_ids.remove(row, n);
            endRemoveRows();
            touched += n;
            structureChanged = true;
        }
        if (j < cover) {
            // New rows beyond what the old window held (entered from below).
            const int n = cover - j;
            beginInsertRows(QModelIndex(), row, row + n - 1);
            for (int k = 0; k < n; ++k) m_ids.insert(row + k, read.ids[j + k]);
            endInsertRows();
            touched += n;
            structureChanged = true;
        }
        if (coversAll && m_ids.size() > cover) {
            // The exposed range itself shrank (total dropped): the rows
            // past it are no longer part of the view.
            const int n = m_ids.size() - cover;
            beginRemoveRows(QModelIndex(), cover, m_ids.size() - 1);
            m_ids.resize(cover);
            endRemoveRows();
            touched += n;
            structureChanged = true;
        }
    } else {
        // ── Adopt: no usable sequence yet (right after a reset, or only
        // part of it) — take the read as the truth for the exposed rows.
        if (target < R0) {
            beginRemoveRows(QModelIndex(), target, R0 - 1);
            m_total = read.total;
            if (m_ids.size() > target) m_ids.resize(target);
            endRemoveRows();
            touched += R0 - target;
            structureChanged = true;
        }
        if (cover > 0) {
            // Rows the read did not reach (the 100k clamp) stay exposed
            // with unknown ids until a later read covers them.
            QList<qint64> ids = read.ids;
            if (ids.size() < target) ids.resize(target, 0);
            if (target > R0) {
                beginInsertRows(QModelIndex(), R0, target - 1);
                // Inside the brackets the row count must already be the
                // new one, whichever formula rowCount() uses.
                m_total = read.total;
                m_ids = ids;
                endInsertRows();
                touched += target - R0;
                structureChanged = true;
            } else {
                // Same count: the rows are already exposed, re-seat their ids.
                m_ids = ids;
            }
            // 反馈轮22:行 → id 的对应关系到这一刻才成立(之前 idAt() 恒 0)。
            // 它不是角色,这一步也没有结构信号——瀑布流的卡高按 id 查封面
            // 比例,绑定在 id 落地前算过一次就停在默认比例上:第二次进视频
            // 页时封面是现成的(同步就绪),比例记得比 id 落地还早,竖屏
            // 视频的卡就全成了横屏。发个版本号让这类绑定重算。
            ++m_idVersion;
            emit idVersionChanged();
        }
    }

    // Positional reads must not mix the previous order's rows into the
    // new one; the visible window refetches on the next data() call.
    m_cache.clear();
    m_cacheStart = -1;
    const int last = rowCount() - 1;
    if (last >= 0) {
        emit dataChanged(index(0), index(last), {});
    }
    m_total = read.total;
    if (m_total != oldTotal) {
        emit totalCountChanged();
    }
    m_stampEpoch = read.epoch;
    m_stampOrder = read.orderEpoch;
    m_adopted = true;
    if (verboseLog()) {
        qDebug() << "[r21] live apply: rows" << R0 << "->" << rowCount()
                 << "touched" << touched << "total" << oldTotal << "->" << read.total
                 << "applied so far" << m_liveApplied;
    }
    m_liveApplied += touched;

    // 退避:按大小/修改时间排序时,内容改写也会让行换位置——每次都得
    // 真重排(工作线程 ~100-200ms/百万行)。连续重排没带来结构变化就
    // 拉长间隔;一有变化回到基础间隔。其余排序的「没变化」是零成本
    // 回答,不需要退避。
    const bool resorting = (m_sortKey == 2 || m_sortKey == 3);
    if (resorting && !structureChanged) {
        m_liveDelay = qMin(m_liveDelay * 2, kLiveMaxMs);
    } else {
        m_liveDelay = kLiveBaseMs;
    }
}

QString FileModel::viewKey() const {
    if (searchMode()) {
        return m_scopeJson + QLatin1String("|q:") + m_query + QLatin1Char('|')
             + QString::number(m_searchSortKey) + (m_searchSortDesc ? QLatin1Char('d') : QLatin1Char('a'));
    }
    return m_scopeJson + QLatin1Char('|') + QString::number(m_sortKey)
         + (m_sortDesc ? QLatin1Char('d') : QLatin1Char('a'));
}

void FileModel::reloadSearch() {
    m_searchDelay = qMin(m_searchDelay * 2, kSearchMaxMs);
    reload();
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

    const QString key = viewKey();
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
        const qint64 total = result.total;
        bridge->freeBrowseResult(&result);
        // 反馈轮21#3:冗余重载短路。同一个视图、总数没变、且 id 序列自上
        // 次重置以来已对齐过索引——重置一遍什么也不会变,只会拆掉全部
        // 委托(滚动位置、选中、悬停全丢)。filesChanged 现在每 ≥600ms
        // 就驱动一次 statsChanged,空结果页/空类别会被这条路径反复重载;
        // 真有变化,排一次实时读取即可(顺序没变时它是零成本回答)。
        if (key == m_viewKey && m_adopted && total == m_total) {
            scheduleLive(0);
            return;
        }
        m_total = total;
    }
    m_viewKey = key;
    m_adopted = false;

    m_cache.clear();
    m_cacheStart = -1;
    m_visible = PAGE_STEP;  // 反馈轮5#3: fresh view starts at one page

    // A new view: the id sequence and its stamps restart. A read still in
    // flight belongs to the old view — clearing the ticket makes
    // onIdsRead drop it on arrival.
    m_ids.clear();
    m_stampEpoch = -1;
    m_stampOrder = -1;
    m_liveTicket = 0;
    m_liveAgain = false;
    m_liveTimer.stop();
    m_searchTimer.stop();
    m_searchDelay = kSearchBaseMs;

    beginResetModel();
    endResetModel();
    emit totalCountChanged();

    // The count above came through the sort cache, which may still be
    // inside its grace window — i.e. it can miss a change that landed
    // while another page was open (no notification will repeat it). One
    // immediate fresh read lines the new view up with the index.
    if (!searchMode()) scheduleLive(0);
}

int FileModel::rowCount(const QModelIndex& parent) const {
    if (parent.isValid()) return 0;
    // 反馈轮21#3:浏览模式下 id 序列一旦确立,它就是「已暴露的行集」——
    // 实时刷新的每个 beginInsert/RemoveRows 前后,行数必须与 m_ids 逐对
    // 自洽(窗口顶部插一行、底部移出一行,中间 rowCount 是 201)。序列
    // 尚未确立时(刚重置)仍按 min(可见上限, 总数) 走位置读取。
    if (!searchMode() && m_adopted) return m_ids.size();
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
    // 反馈轮21#3:补上新增行的 id(走缓存的便宜通路即可:下一次实时
    // 读取会把整段序列对齐到索引)。id 序列尚未建立时保持为空,由那
    // 一次读取整体收编。
    auto* bridge = EngineBridge::instance();
    if (bridge && !searchMode() && m_ids.size() == oldCount) {
        const EngineBridge::IdsRead tail = bridge->browseIds(
            m_scopeJson, m_sortKey, m_sortDesc, oldCount, newCount - oldCount,
            /*mode*/ 0, -1, -1);
        for (int i = 0; i < newCount - oldCount; ++i) m_ids.push_back(tail.ids.value(i, 0));
    }
    endInsertRows();
}

qint64 FileModel::idAt(int row) const {
    if (row < 0) return 0;
    if (row < m_ids.size()) return m_ids[row];
    // 反馈轮22:序列还没被读取收编的那一小段窗口(刚重置后的头几百毫秒)。
    // 行数据本来就从位置缓存来,缓存里每行带着自己的 id——直接给出去,
    // 瀑布流一进页就按真实比例排布。不然要等异步读取落地(见 idVersion)
    // 才重排一次:重进页面时整墙卡先横后竖跳一下。只对已暴露的行走这
    // 条路,取的是视图本来就要取的那一页,不多打引擎。
    if (searchMode() || row >= m_visible || row >= m_total) return 0;
    ensureCached(row);
    const int ci = row - m_cacheStart;
    if (ci < 0 || ci >= m_cache.size()) return 0;
    return m_cache[ci].id;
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
