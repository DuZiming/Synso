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
#include <QQuickImageProvider>
#include <QThread>
#include <QElapsedTimer>
#ifdef Q_OS_WIN
#include <windows.h>
// 反馈轮16#2:音频解码层。MCI 只认 waveaudio/mpegvideo 设备,ogg/m4a/
// aac/flac 一律打不开、部分机器连 mp3 都开不了;Media Foundation 是现代
// 解码管线(mp3/aac/m4a/flac/wav/wma 系统自带,ogg/opus 走已装的媒体
// 扩展),CoCreateInstance 激活,零 Qt 依赖。
#include <mfapi.h>
#include <mfmediaengine.h>
#include <atomic>
#pragma comment(lib, "mfplat.lib")
#pragma comment(lib, "mfuuid.lib")   // CLSID_MFMediaEngineClassFactory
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

// 反馈轮13#5→16#2:单流音频。底层从 MCI(winmm)换成 Media
// Foundation:MCI 只认 waveaudio/mpegvideo 设备,ogg/m4a/aac/flac
// 打不开、部分机器 mp3 也开不了;MF 走系统解码器覆盖面完整。
// 交互契约不变:换曲=停旧播新,单流,失败发 audioPlayFailed。
// 反馈轮15#5 语义保留:audioResume 返回是否真恢复了暂停中的流。
#ifdef Q_OS_WIN
namespace {
// MF 的事件回调对象(引擎持有;引用计数原子,回调线程是 MF 工作线程)。
// 只做排队转发——绝不在 MF 线程碰 Qt 对象。
class SynsoMfNotify : public IMFMediaEngineNotify {
public:
    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_POINTER;
        if (riid == __uuidof(IUnknown) ||
            riid == __uuidof(IMFMediaEngineNotify)) {
            *ppv = static_cast<IMFMediaEngineNotify*>(this);
            AddRef();
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }
    STDMETHODIMP_(ULONG) AddRef() override { return ++m_refs; }
    STDMETHODIMP_(ULONG) Release() override {
        const ULONG n = --m_refs;
        if (n == 0) delete this;
        return n;
    }
    STDMETHODIMP EventNotify(DWORD event, DWORD_PTR param1, DWORD) override {
        if (auto* obj = EngineBridge::instance()) {
            const quint32 ev = event;
            const quintptr p1 = param1;
            // 以 obj 为上下文排队:obj 若已销毁,调用自动作废
            QMetaObject::invokeMethod(obj, [obj, ev, p1]() {
                obj->mfEvent(ev, p1);
            }, Qt::QueuedConnection);
        }
        return S_OK;
    }
private:
    std::atomic<ULONG> m_refs{1};
};
}
#endif

void EngineBridge::audioPlay(const QString& path) {
    if (!ensureMfEngine()) {
        qWarning() << "MF engine unavailable, cannot play:" << path;
        emit audioPlayFailed(path);
        return;
    }
    m_audioPath = path;
    // 本地文件走 file:/// URL(QUrl 负责中文/空格的百分号转义);
    // SetSource 即切源(旧流停),Play 隐含 Load。
    const QString url = QUrl::fromLocalFile(path).toString();
    BSTR src = SysAllocStringLen(reinterpret_cast<const OLECHAR*>(url.utf16()),
                                 UINT(url.length()));
    HRESULT hr = m_mfEngine->SetSource(src);
    SysFreeString(src);
    if (SUCCEEDED(hr)) hr = m_mfEngine->Play();
    if (FAILED(hr)) {
        // 同步失败(参数/引擎态);解码器缺失等异步失败走 ERROR 事件
        qWarning() << "MF play failed:" << path << "hr:" << Qt::hex << uint(hr);
        emit audioPlayFailed(path);
    }
}

void EngineBridge::audioPause() {
    if (m_mfEngine) m_mfEngine->Pause();
}

// 暂停中的流 → Play 恢复,返回 true;没有暂停流(播完/没在播)返回
// false,由 QML 决定重播哪首——不在这里猜 m_audioPath。
bool EngineBridge::audioResume() {
    if (m_mfEngine && m_mfEngine->IsPaused()) {
        m_mfEngine->Play();
        return true;
    }
    return false;
}

void EngineBridge::audioStop() {
    if (m_mfEngine) {
        m_mfEngine->Shutdown();   // 停回调、断管线
        m_mfEngine->Release();
        m_mfEngine = nullptr;     // 下次 audioPlay 重建
    }
    m_audioPath.clear();
}

bool EngineBridge::audioIsPlaying() {
    // 无 IsPlaying:未暂停且未播完 = 在播(或正在起播,按钮指示够用)
    return m_mfEngine && !m_mfEngine->IsPaused() && !m_mfEngine->IsEnded();
}

// 懒建 MF 引擎(MFStartup 一次 + 类工厂 CreateInstance)。事件回调经
// MF_MEDIA_ENGINE_CALLBACK 属性挂上;flags=0(异步事件投递)。
bool EngineBridge::ensureMfEngine() {
#ifdef Q_OS_WIN
    if (m_mfEngine) return true;
    static const bool mfUp = SUCCEEDED(MFStartup(MF_VERSION, MFSTARTUP_FULL));
    if (!mfUp) return false;
    IMFAttributes* attrs = nullptr;
    if (FAILED(MFCreateAttributes(&attrs, 1))) return false;
    attrs->SetUnknown(MF_MEDIA_ENGINE_CALLBACK, new SynsoMfNotify());
    IMFMediaEngineClassFactory* factory = nullptr;
    HRESULT hr = CoCreateInstance(CLSID_MFMediaEngineClassFactory, nullptr,
                                  CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&factory));
    if (SUCCEEDED(hr)) {
        IMFMediaEngine* engine = nullptr;
        hr = factory->CreateInstance(0, attrs, &engine);
        if (SUCCEEDED(hr)) m_mfEngine = engine;
        factory->Release();
    }
    attrs->Release();
    return SUCCEEDED(hr);
#else
    return false;
#endif
}

// MF 事件在 GUI 线程的处理(只关心失败;播完由 audioIsPlaying 轮询自然
// 回落,QML 250ms 轮询已覆盖)。
void EngineBridge::mfEvent(quint32 event, quintptr param1) {
    if (!m_mfEngine) return;
    if (event == MF_MEDIA_ENGINE_EVENT_ERROR) {
        qWarning() << "MF audio error:" << Qt::hex << uint(param1)
                   << "on" << m_audioPath;
        if (!m_audioPath.isEmpty()) emit audioPlayFailed(m_audioPath);
    }
}

// ── 反馈轮20#2:视频瀑布流封面/悬停预览 ──
// 懒建(首次要封面时);帧经 synso::VideoPreview 的工作线程解码,信号
// 排队回 GUI 线程,出图走 image://vposter 提供者(main.cpp 注册)。
synso::VideoPreview* EngineBridge::videoPreview() {
    if (!m_videoPreview) {
        m_videoPreview = new synso::VideoPreview(this);
        connect(m_videoPreview, &synso::VideoPreview::frameReady,
                this, &EngineBridge::videoFrameReady);
    }
    return m_videoPreview;
}

void EngineBridge::videoRequestPoster(qint64 id, const QString& path) {
    videoPreview()->requestPoster(id, path);
}

void EngineBridge::videoHoverStart(qint64 id, const QString& path) {
    videoPreview()->hoverStart(id, path);
}

void EngineBridge::videoHoverStop() {
    if (m_videoPreview) m_videoPreview->hoverStop();
}

QQmlImageProviderBase* EngineBridge::takeVposterProvider() {
    return videoPreview()->takeProvider();
}

static EngineBridge* s_instance = nullptr;

EngineBridge* EngineBridge::instance() {
    return s_instance;
}

// fs-changed 的节流窗口:一批变更落盘后最多这么久,界面统一刷一次。
// 监听自身 500ms 静默窗 + 2s 上限,这里再留一点余量让连发的事件并进
// 同一刷(实测空闲机器 0.4 次/秒、毫秒级突发)。
static constexpr int kFsDebounceMs = 250;
static constexpr int kFsDebounceMaxMs = 1500;

// 析构等在飞引擎读取落地的上限:5ms 一拍,最多 60 秒。
static constexpr int kCloseWaitSpins = 12'000;

// 冒烟/排障日志开关:设了 SYNSO_DEBUG_LOG 才打(空闲时 fs-changed 不断,
// 默认不多写一行)。
bool synsoVerboseLog()
{
    static const bool on = qEnvironmentVariableIsSet("SYNSO_DEBUG_LOG");
    return on;
}

EngineBridge::EngineBridge(QObject* parent) : QObject(parent) {
    s_instance = this;
    qRegisterMetaType<EngineBridge::IdsRead>("EngineBridge::IdsRead");
    m_fsTimer = new QTimer(this);
    m_fsTimer->setSingleShot(true);
    m_fsTimer->setInterval(kFsDebounceMs);
    connect(m_fsTimer, &QTimer::timeout, this, &EngineBridge::onFsDebounce);
}

EngineBridge::~EngineBridge() {
    // 在飞的异步 id 读取先落地(它们握着引擎句柄和 this):每个工作线程
    // 开头原子地计数,收尾(含排队回 GUI 线程那一步)之后才减回去,
    // 所以计数归零即 nobody 再碰 this / 句柄。
    m_closing.store(true);
    for (int spin = 0; m_idsInFlight.load() != 0 && spin < kCloseWaitSpins; ++spin) {
        QThread::msleep(5);
    }
    if (m_idsInFlight.load() != 0) {
        qWarning() << "EngineBridge: closing with" << m_idsInFlight.load()
                   << "engine read(s) still in flight";
    }
    audioStop();   // MF 引擎先 Shutdown(退出时不留活动音频管线)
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
    // 反馈轮21#1/#3:开监听。此前只有旧的 Tauri 壳调过 start_watcher,
    // Qt 版从没启动过——扫描之后新增/修改/删除的文件对所有页面都
    // 不可见,只能重扫。订阅先于启动,第一批事件不会漏。失败不致命
    //(只是退回「只有扫描才更新」),但要留痕。
    const int watcherRc = synso_start_watcher(m_handle);
    if (watcherRc != 0) {
        qWarning() << "EngineBridge: filesystem watcher failed to start, rc =" << watcherRc
                   << "- live updates are off until the next scan";
    }
    refreshStats();
    qDebug() << "EngineBridge: engine opened, watcher rc =" << watcherRc;
}

// ── 反馈轮21#3:实时刷新的 id 读取 ──

EngineBridge::IdsRead EngineBridge::browseIds(const QString& scopeJson, int sortKey,
                                               bool sortDesc, int offset, int limit,
                                               int mode, qint64 sinceEpoch,
                                               qint64 sinceOrder) {
    IdsRead read;
    if (!m_handle) return read;
    const QByteArray scope = scopeJson.toUtf8();
    qint64 epoch = 0, order = 0;
    SynsoIdResult r = synso_browse_ids(m_handle, scope.constData(), sortKey,
                                       sortDesc ? 1 : 0, offset, limit, mode,
                                       sinceEpoch, sinceOrder, &epoch, &order);
    if (r.count < 0) {
        synso_free_id_result(&r);
        return read;   // valid = false: 顺序没动
    }
    read.valid = true;
    read.total = r.total;
    read.epoch = epoch;
    read.orderEpoch = order;
    read.ids.reserve(r.count);
    for (int i = 0; i < r.count; ++i) read.ids.push_back(r.ids[i]);
    synso_free_id_result(&r);
    return read;
}

int EngineBridge::browseIdsAsync(const QString& scopeJson, int sortKey,
                                 bool sortDesc, int offset, int limit, int mode,
                                 qint64 sinceEpoch, qint64 sinceOrder) {
    static std::atomic<int> s_ticket{1};
    const int ticket = s_ticket.fetch_add(1) + 1;
    if (!m_handle || m_closing.load()) {
        IdsRead empty;
        QMetaObject::invokeMethod(this, [this, ticket, empty]() {
            emit idsReadReady(ticket, empty);
        }, Qt::QueuedConnection);
        return ticket;
    }
    SynsoEngineHandle* h = m_handle;
    m_idsInFlight.fetch_add(1);
    if (m_closing.load()) {
        // 析构已经越过了等待点:不再排队,直接收摊。
        m_idsInFlight.fetch_sub(1);
        return ticket;
    }
    (void)QtConcurrent::run([this, h, ticket, scopeJson, sortKey, sortDesc,
                             offset, limit, mode, sinceEpoch, sinceOrder]() {
        IdsRead read;
        qint64 epoch = 0, order = 0;
        const QByteArray scope = scopeJson.toUtf8();
        QElapsedTimer t0;
        t0.start();
        SynsoIdResult r = synso_browse_ids(h, scope.constData(), sortKey,
                                           sortDesc ? 1 : 0, offset, limit, mode,
                                           sinceEpoch, sinceOrder, &epoch, &order);
        if (synsoVerboseLog()) {
            qDebug() << "[r21] ids read ticket" << ticket << "mode" << mode
                     << "valid" << (r.count >= 0) << "rows" << r.count << "total" << r.total
                     << "took" << t0.elapsed() << "ms";
        }
        if (r.count >= 0) {
            read.valid = true;
            read.total = r.total;
            read.epoch = epoch;
            read.orderEpoch = order;
            read.ids.reserve(r.count);
            for (int i = 0; i < r.count; ++i) read.ids.push_back(r.ids[i]);
        }
        synso_free_id_result(&r);
        QMetaObject::invokeMethod(this, [this, ticket, read]() {
            emit idsReadReady(ticket, read);
        }, Qt::QueuedConnection);
        m_idsInFlight.fetch_sub(1);
    });
    return ticket;
}

void EngineBridge::noteFsChanged() {
    m_fsEvents.fetch_add(1);
    if (synsoVerboseLog()) qDebug() << "[r21] fs-changed raw event #" << m_fsEvents.load();
    // 窗口已经开到上限(事件连发不停):现在就交付,不再顺延。
    if (m_fsTimer->isActive() && m_fsWindow.isValid()
        && m_fsWindow.elapsed() >= kFsDebounceMaxMs) {
        m_fsTimer->stop();
        onFsDebounce();
        return;
    }
    if (!m_fsTimer->isActive()) m_fsWindow.start();
    m_fsTimer->start();   // 每个事件重新起算:最后一个事件之后 kFsDebounceMs 交付
}

void EngineBridge::onFsDebounce() {
    if (synsoVerboseLog()) {
        qDebug() << "[r21] fs-changed batch delivered after"
                 << (m_fsWindow.isValid() ? m_fsWindow.elapsed() : 0) << "ms (raw events so far:"
                 << m_fsEvents.load() << ")";
    }
    m_fsWindow.invalidate();
    refreshStats();
    emit filesChanged();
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
    QElapsedTimer t0;
    if (synsoVerboseLog()) t0.start();
    // capacityTree() returns the C-owned buffer's QByteArray shallow
    // copy — copy to QString FIRST, then free the C side.
    char* json = synso_capacity_tree(m_handle, rootPath.toUtf8().constData(), depth);
    if (!json) return QString();
    QString result = QString::fromUtf8(json);
    synso_free_string(json);
    if (synsoVerboseLog()) {
        qDebug() << "[r21] capacity tree" << rootPath << "depth" << depth << "chars" << result.size()
                 << "took" << t0.elapsed() << "ms";
    }
    return result;
}

// 反馈轮16#5:library_stats 要拿 store 锁,而全盘扫描的 scan_cycle
// 从头到尾持有 store 锁(走完整个卷才放)——同步调用会让 GUI 线程
// 在扫描期间整个冻住:点"开始扫描"后 30 秒内状态栏定时器一触发,
// 窗口就"未响应"。异步化(同 r15#9 volumeListAsync 的套路):工作
// 线程取数,结果排队回 GUI 线程再写 m_stats、发 statsChanged。
// 反馈轮21:热索引就绪后引擎侧已经不碰 store 锁(文件数/字节数是
// 热索引计数器,毫秒级);仍留在工作线程,是因为启动时那一次要等
// 热索引装载完(界面把第一次 statsChanged 当「引擎就绪」)。在飞时
// 又来的请求记进 m_statsAgain,落地后补跑一次,不再丢。
void EngineBridge::refreshStats() {
    if (!m_handle || m_closing.load()) return;
    if (m_statsBusy.exchange(true)) {
        m_statsAgain.store(true);
        return;
    }
    runStatsRefresh();
}

void EngineBridge::runStatsRefresh() {
    SynsoEngineHandle* h = m_handle;
    // 与 browseIdsAsync 同一纪律:工作线程握着引擎句柄和 this,计进
    // 在飞数,析构等它收尾再关句柄(此前这一路不计——启动后立刻关窗,
    // 第一次统计还排在热索引装载后面,句柄先关就是退出时在已释放的
    // 引擎里醒来)。
    m_idsInFlight.fetch_add(1);
    if (m_closing.load()) {
        m_idsInFlight.fetch_sub(1);
        return;
    }
    (void)QtConcurrent::run([this, h]() {
        const SynsoLibraryStatsC st = synso_library_stats(h);
        QMetaObject::invokeMethod(this, [this, st]() {
            m_stats = st;
            m_statsBusy.store(false);
            emit statsChanged();
            if (m_statsAgain.exchange(false)) refreshStats();
        }, Qt::QueuedConnection);
        m_idsInFlight.fetch_sub(1);
    });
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

int EngineBridge::applyScanOptions(const QString& volumesNl, const QString& exclusionsNl,
                                   const QString& inclusionsNl) {
    if (!m_handle) return -1;
    return synso_set_scan_options(m_handle, volumesNl.toUtf8().constData(),
                                  exclusionsNl.toUtf8().constData(),
                                  inclusionsNl.toUtf8().constData());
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
            // 扫描结束 = 热索引整体换新(扫描本身不发 fs-changed):同一
            // 节流入口走一遍,开着的列表也会对齐到扫描结果。
            obj->noteFsChanged();
            break;
        case 2: // scan-failed
            // 反馈轮16#5:不再只打日志——上抛信号,QML 给可见反馈
            emit obj->scanFailed(json["message"].toString());
            qWarning() << "Scan failed:" << json["message"].toString();
            break;
        case 3: // fs-changed
            // 反馈轮21#1/#3:此前这里是空的(注释写着「不该到这里」),
            // 事件到了 Qt 也被丢掉。节流后刷新统计 + 通知列表模型。
            obj->noteFsChanged();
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
    // 反馈轮21:哈希计数最多落后文件数一个限速窗口(刚删掉一批文件时
    // 分子还没重数)——封顶 100%,不出现「删了文件反而超过 100%」。
    const qint64 hashed = qMin(m_stats.hashed_full, m_stats.files);
    int pct = static_cast<int>(hashed * 100 / m_stats.files);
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
