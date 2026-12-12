#include "engine_bridge.h"
#include <QMetaObject>
#include <QCoreApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QDateTime>
#include <QDesktopServices>
#include <QGuiApplication>
#include <QClipboard>
#include <QProcess>
#include <QFileInfo>
#include <QUrl>
#include <QQuickWindow>
#include <QDebug>
#include <QtConcurrent/QtConcurrent>
#ifdef Q_OS_WIN
#include <windows.h>
#endif

// 反馈轮7#1:后台进程直接 requestActivate 会被 Windows 前台锁拒绝——
// 双 Ctrl 来自全局键盘钩子,输入并没有进本进程消息队列,拿不到前台权。
// AttachThreadInput 短暂挂到当前前台线程再 SetForegroundWindow,是原生
// 启动器(Everything/Listary)同款兜底,确定性把窗口提到前台。
void EngineBridge::forceForeground(QObject* win) {
#ifdef Q_OS_WIN
    auto* qw = qobject_cast<QQuickWindow*>(win);
    if (!qw) return;
    HWND h = reinterpret_cast<HWND>(qw->winId());
    if (!h) return;
    HWND fg = GetForegroundWindow();
    const DWORD fgThread = fg ? GetWindowThreadProcessId(fg, nullptr) : 0;
    const DWORD myThread = GetCurrentThreadId();
    const bool attached = fgThread != 0 && fgThread != myThread
                          && AttachThreadInput(myThread, fgThread, TRUE);
    BringWindowToTop(h);
    SetForegroundWindow(h);
    SetFocus(h);
    if (attached) AttachThreadInput(myThread, fgThread, FALSE);
#else
    Q_UNUSED(win)
#endif
}

// 反馈轮13#5:系统 MCI 单流音频。alias 固定 synsoaudio——open 新文件
// 前先 close,天然实现"点 B 时 A 停"。
// 反馈轮14#3:open 不再写死 type mpegvideo——MCI 按扩展名自动选设备
// (wav→waveaudio, mp3→mpegvideo),写死会在部分机器上 wav 打不开,
// 表现就是"点播放没反应"。失败路径补 qWarning,下次有据可查。
namespace {
bool mciSend(const wchar_t* cmd) {
    return mciSendStringW(cmd, nullptr, 0, nullptr) == 0;
}
QString mciStatus() {
    wchar_t buf[64] = {0};
    mciSendStringW(L"status synsoaudio mode", buf, 64, nullptr);
    return QString::fromWCharArray(buf);
}
}

void EngineBridge::audioPlay(const QString& path) {
    mciSend(L"close synsoaudio");
    const QString cmd = QStringLiteral("open \"") + path + QStringLiteral("\" alias synsoaudio");
    if (!mciSend(reinterpret_cast<const wchar_t*>(cmd.utf16()))) {
        wchar_t err[128] = {0};
        mciGetErrorStringW(mciSendStringW(reinterpret_cast<const wchar_t*>(cmd.utf16()), nullptr, 0, nullptr), err, 128);
        qWarning() << "MCI open failed:" << path << "err:" << QString::fromWCharArray(err);
        // 反馈轮15#5:m4a/ogg 等系统 MCI 不吃的格式,打开即失败——上报
        // QML 把"当前播放"状态清掉,按钮不再假绿;绝不能静默落回
        // 上一首能播的(m_audioPath 不动)。
        emit audioPlayFailed(path);
        return;
    }
    m_audioPath = path;
    if (!mciSend(L"play synsoaudio")) {
        qWarning() << "MCI play failed:" << path;
        emit audioPlayFailed(path);
    }
}

void EngineBridge::audioPause()   { mciSend(L"pause synsoaudio"); }
// 反馈轮14#3:播完(stopped)或设备不在时,resume 是空操作——补拉
// m_audioPath 重新 open+play,听完再点一次按钮能从头再播。
// 反馈轮15#5:返回是否真的 resume 了(false = 没有暂停中的流,由
// QML 决定重播哪一首——不能在这里猜 m_audioPath,那会在点开一个
// 播不了的格式后"播了上一首能播的")。
bool EngineBridge::audioResume() {
    if (mciStatus().compare(QStringLiteral("paused"), Qt::CaseInsensitive) == 0) {
        mciSend(L"resume synsoaudio");
        return true;
    }
    return false;
}
void EngineBridge::audioStop()    { mciSend(L"close synsoaudio"); m_audioPath.clear(); }

bool EngineBridge::audioIsPlaying() {
    return mciStatus().compare(QStringLiteral("playing"), Qt::CaseInsensitive) == 0;
}

static EngineBridge* s_instance = nullptr;

EngineBridge* EngineBridge::instance() {
    return s_instance;
}

EngineBridge::EngineBridge(QObject* parent) : QObject(parent) {
    s_instance = this;
}

EngineBridge::~EngineBridge() {
    if (m_handle) {
        synso_engine_close(m_handle);
        m_handle = nullptr;
    }
    s_instance = nullptr;
}

void EngineBridge::open(const QString& dbPath) {
    m_handle = synso_engine_open(dbPath.toUtf8().constData());
    if (!m_handle) {
        qWarning() << "EngineBridge: failed to open engine at" << dbPath;
        return;
    }
    synso_set_callback(m_handle, &EngineBridge::onRustEvent);
    refreshStats();
    qDebug() << "EngineBridge: engine opened";
}

SynsoBrowseResult EngineBridge::browse(const QByteArray& scopeJson,
                                        int sortKey, bool sortDesc,
                                        int offset, int limit) {
    if (!m_handle) return {};
    return synso_browse(m_handle, scopeJson.constData(), sortKey,
                        sortDesc ? 1 : 0, offset, limit);
}

SynsoBrowseResult EngineBridge::search(const QString& query, const QString& scopeJson,
                                        int sortKey, bool sortDesc, int offset, int limit) {
    if (!m_handle) return {};
    return synso_search(m_handle, query.toUtf8().constData(),
                        scopeJson.toUtf8().constData(), sortKey,
                        sortDesc ? 1 : 0, offset, limit);
}

void EngineBridge::freeBrowseResult(SynsoBrowseResult* result) {
    synso_free_browse_result(result);
}

int64_t* EngineBridge::railCounts() {
    if (!m_handle) return nullptr;
    return synso_rail_counts(m_handle);
}

void EngineBridge::freeRailCounts(int64_t* counts) {
    synso_free_i64_array(counts);
}

void EngineBridge::scanStart() {
    if (m_handle) synso_scan_start(m_handle);
}

void EngineBridge::dedupStart() {
    if (m_handle) synso_dedup_start(m_handle);
}

int EngineBridge::deleteToTrash(const QList<qint64>& ids) {
    if (!m_handle || ids.isEmpty()) return 0;
    int deleted = synso_delete_to_trash(m_handle, ids.constData(),
                                        static_cast<int32_t>(ids.size()));
    if (deleted >= 0) {
        refreshStats();
        emit filesChanged();
    }
    return deleted;
}

QByteArray EngineBridge::capacityTree(const QString& rootPath, int depth) {
    if (!m_handle) return {};
    char* json = synso_capacity_tree(m_handle, rootPath.toUtf8().constData(), depth);
    if (!json) return {};
    QByteArray result(json);
    synso_free_string(json);
    return result;
}

void EngineBridge::freeString(char* s) {
    synso_free_string(s);
}

QString EngineBridge::capacityTreeJson(const QString& rootPath, int depth) {
    if (!m_handle) return QString();
    // capacityTree() returns the C-owned buffer's QByteArray shallow
    // copy — copy to QString FIRST, then free the C side.
    char* json = synso_capacity_tree(m_handle, rootPath.toUtf8().constData(), depth);
    if (!json) return QString();
    QString result = QString::fromUtf8(json);
    synso_free_string(json);
    return result;
}

void EngineBridge::refreshStats() {
    if (!m_handle) return;
    m_stats = synso_library_stats(m_handle);
    emit statsChanged();
}

QString EngineBridge::volumeListJson() {
    if (!m_handle) return QStringLiteral("[]");
    char* json = synso_volume_list(m_handle);
    if (!json) return QStringLiteral("[]");
    QString result = QString::fromUtf8(json);
    synso_free_string(json);
    return result;
}

// 反馈轮15#9:卷枚举/容量查询走 Win32(GetDiskFreeSpaceEx 等),遇到
// 掉线的网络卷会阻塞数秒——同步调用的瞬间整个 GUI 无响应。异步化:
// 工作线程取数,结果经 volumeListReady 信号回 GUI 线程。
void EngineBridge::volumeListAsync() {
    if (!m_handle) { emit volumeListReady(QStringLiteral("[]")); return; }
    auto* h = m_handle;
    (void)QtConcurrent::run([this, h]() {
        char* json = synso_volume_list(h);
        QString result = json ? QString::fromUtf8(json) : QStringLiteral("[]");
        if (json) synso_free_string(json);
        QMetaObject::invokeMethod(this, [this, result]() {
            emit this->volumeListReady(result);
        }, Qt::QueuedConnection);
    });
}

QString EngineBridge::settingsGetJson() {
    if (!m_handle) return QStringLiteral("{}");
    char* json = synso_settings_get(m_handle);
    if (!json) return QStringLiteral("{}");
    QString result = QString::fromUtf8(json);
    synso_free_string(json);
    return result;
}

int EngineBridge::settingsSetJson(const QString& json) {
    if (!m_handle) return -1;
    return synso_settings_set(m_handle, json.toUtf8().constData());
}

int EngineBridge::applyScanOptions(const QString& volumesNl, const QString& exclusionsNl) {
    if (!m_handle) return -1;
    return synso_set_scan_options(m_handle, volumesNl.toUtf8().constData(),
                                  exclusionsNl.toUtf8().constData());
}

// ── Quick-search window support ──

QString EngineBridge::parsePreview(const QString& query) {
    if (!m_handle) return QStringLiteral("{}");
    char* json = synso_parse_preview(m_handle, query.toUtf8().constData());
    if (!json) return QStringLiteral("{}");
    QString result = QString::fromUtf8(json);
    synso_free_string(json);
    return result;
}

static QString fileAbsPathOf(SynsoEngineHandle* handle, qint64 id) {
    char* p = synso_file_abs_path(handle, id);
    if (!p) return QString();
    QString result = QString::fromUtf8(p);
    synso_free_string(p);
    return result;
}

void EngineBridge::quickOpen(qint64 id) {
    if (!m_handle) return;
    const QString abs = fileAbsPathOf(m_handle, id);
    if (abs.isEmpty()) return;
    QDesktopServices::openUrl(QUrl::fromLocalFile(abs));
}

void EngineBridge::quickReveal(qint64 id) {
    if (!m_handle) return;
    const QString abs = fileAbsPathOf(m_handle, id);
    if (abs.isEmpty()) return;
#ifdef Q_OS_WIN
    // Explorer's /select needs the file (not dir) spelling, comma-joined.
    QProcess::startDetached("explorer",
                            {QString("/select,"), abs});
#else
    QDesktopServices::openUrl(QUrl::fromLocalFile(QFileInfo(abs).absolutePath()));
#endif
}

void EngineBridge::quickCopyPath(qint64 id) {
    if (!m_handle) return;
    const QString abs = fileAbsPathOf(m_handle, id);
    if (abs.isEmpty()) return;
    QGuiApplication::clipboard()->setText(abs);
}

// ── Rust → Qt event bridge ──

void EngineBridge::onRustEvent(int32_t type, const char* payload) {
    // This runs on the Rust event-forwarder thread. We MUST dispatch
    // to the Qt main thread via QueuedConnection — touching QML/Qt
    // objects from a non-GUI thread is undefined behavior.
    auto* obj = s_instance;
    if (!obj) return;

    QByteArray payloadCopy(payload);
    int32_t typeCopy = type;

    QMetaObject::invokeMethod(qApp, [obj, typeCopy, payloadCopy]() {
        QJsonDocument doc = QJsonDocument::fromJson(payloadCopy);
        QJsonObject json = doc.object();

        switch (typeCopy) {
        case 0: // scan-progress
            emit obj->scanProgress(
                json["done"].toInteger(), json["total"].toInteger());
            break;
        case 1: // scan-finished
            emit obj->scanFinished(
                json["files"].toInteger(), json["dirs"].toInteger());
            obj->refreshStats();
            break;
        case 2: // scan-failed
            qWarning() << "Scan failed:" << json["message"].toString();
            break;
        case 3: // fs-changed (consumed by Rust, shouldn't reach here)
            break;
        case 5: // dedup-finished
            emit obj->dedupFinished(json["groups"].toInteger());
            break;
        case 6: // quick-invoke (double-Ctrl summon)
            emit obj->quickInvoke();
            break;
        default:
            break;
        }
    }, Qt::QueuedConnection);
}

// ── Stats property formatters ──

static QString formatBytes(int64_t bytes) {
    double s = static_cast<double>(bytes);
    if (s < 1024) return QString("%1 B").arg(bytes);
    if (s < 1048576) return QString::asprintf("%.1f KB", s / 1024);
    if (s < 1073741824) return QString::asprintf("%.1f MB", s / 1048576);
    if (s < 1099511627776.0) return QString::asprintf("%.1f GB", s / 1073741824);
    return QString::asprintf("%.1f TB", s / 1099511627776.0);
}

QString EngineBridge::totalBytesText() const {
    return formatBytes(m_stats.total_bytes);
}

QString EngineBridge::hashPercentText() const {
    if (m_stats.files <= 0) return "—";
    int pct = static_cast<int>(m_stats.hashed_full * 100 / m_stats.files);
    return QString("%1%").arg(pct);
}

QString EngineBridge::lastScanText() const {
    if (m_stats.last_scan_at <= 0) return "—";
    QDateTime dt = QDateTime::fromSecsSinceEpoch(m_stats.last_scan_at);
    return dt.toString("yyyy-MM-dd hh:mm");
}

// ── 反馈轮6#2:五联分类计数 ──

QList<qint64> EngineBridge::railCountsList() {
    QList<qint64> out {0, 0, 0, 0, 0};
    if (!m_handle) return out;
    if (int64_t* counts = synso_rail_counts(m_handle)) {
        for (int i = 0; i < 5; i++) out[i] = counts[i];
        synso_free_i64_array(counts);
    }
    return out;
}

// ── 反馈轮8#2:搜索态的五联分类计数(左栏角标随查询变更) ──

QList<qint64> EngineBridge::searchCountsList(const QString& query) {
    QList<qint64> out {0, 0, 0, 0, 0};
    if (!m_handle) return out;
    const QByteArray q = query.toUtf8();
    if (int64_t* counts = synso_search_counts(m_handle, q.constData())) {
        for (int i = 0; i < 5; i++) out[i] = counts[i];
        synso_free_i64_array(counts);
    }
    return out;
}

// ── 反馈轮6#5:物理硬盘 → 分区映射 ──

QString EngineBridge::diskMapJson() {
    ensureDiskMapFetched();
    return m_diskMapJson;
}

void EngineBridge::ensureDiskMapFetched() {
    if (m_diskMapFetched) return;
    m_diskMapFetched = true;
    // Get-Disk/Get-Partition 一次采集(非管理员可用),UTF-8 输出。
    // 失败(无 PowerShell/超时)重置标志,下次 diskMapJson 再试;连续
    // 失败则停留在空映射——QML 回退到按卷平铺。
    auto* proc = new QProcess(this);
    connect(proc, &QProcess::finished, this, [this, proc](int code, QProcess::ExitStatus) {
        proc->deleteLater();
        QString out = QString::fromUtf8(proc->readAllStandardOutput()).trimmed();
        if (code != 0 || out.isEmpty()) {
            m_diskMapFetched = false;  // 下次进入容量页重试
            return;
        }
        // ConvertTo-Json 对单元素管道输出 "{...}" 而非 "[{...}]" —— 包一层。
        if (out.startsWith(QLatin1Char('{'))) out = QStringLiteral("[") + out + QStringLiteral("]");
        m_diskMapJson = out;
        emit diskMapReady();
    });
    connect(proc, &QProcess::errorOccurred, this, [this, proc]() {
        proc->deleteLater();
        m_diskMapFetched = false;  // 启动失败同样允许下次重试
    });
    proc->start(QStringLiteral("powershell"),
                {QStringLiteral("-NoProfile"), QStringLiteral("-NonInteractive"),
                 QStringLiteral("-Command"),
                 QStringLiteral("[Console]::OutputEncoding=[Text.Encoding]::UTF8; ")
                 + QStringLiteral("Get-Disk | ForEach-Object { [pscustomobject]@{ ")
                 + QStringLiteral("name = ($_.FriendlyName + ' ' + [math]::Round($_.Size/1GB,1).ToString() + 'GB'); ")
                 + QStringLiteral("size = [uint64]$_.Size; ")
                 + QStringLiteral("partitions = @((Get-Partition -DiskNumber $_.Number -ErrorAction SilentlyContinue | ")
                 + QStringLiteral("Where-Object DriveLetter | ForEach-Object { \"$($_.DriveLetter):\\\" })) } } | ConvertTo-Json -Compress")});
}
