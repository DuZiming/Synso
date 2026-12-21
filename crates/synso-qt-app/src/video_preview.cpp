#include "video_preview.h"

#include <QDir>
#include <QElapsedTimer>
#include <QQuickImageProvider>

// ── Media Foundation ──
#ifdef Q_OS_WIN
#include <windows.h>
#include <mfapi.h>
#include <mfobjects.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <propvarutil.h>
#include <shlwapi.h>
#pragma comment(lib, "mfplat.lib")
#pragma comment(lib, "mfreadwrite.lib")
#pragma comment(lib, "shlwapi.lib")
#endif

namespace synso {

// 提供者单例指针(本编译单元私有):工作线程压帧、GUI 线程取帧。
// 门面析构时先停线程再置空,工作线程不会摸到悬空指针。
static VposterProvider* g_provider = nullptr;

// SourceReader 定位用的时间格式 GUID:全零 = 100 纳秒单位(文档口径;
// SDK 的 GUID_NULL 带 IID 包装,与 REFGUID 形参匹配不上)
static const GUID kMediaTime100ns = {};

namespace {

// 帧库存量上限(按字节)。封面按 440 宽存,横屏 ≈ 0.44MB/张、竖屏 ≈
// 1.4MB/张——不设上限的话,把视频页滚到底会攒下几百 MB。
constexpr qint64 kFrameBudgetBytes = 160ll << 20;
constexpr int kFrameMaxWidth = 440;
// 封面取第 1 秒(第 0 帧常是黑场);悬停预览也从这里起播,首帧与封面
// 是同一画面,起播不跳。
constexpr qint64 kPosterSeek100ns = 1ll * 10000000ll;
// 预览只播开头这么长(反馈轮20#2:「播放简短内容」),到头回卷。
constexpr qint64 kPreviewSpan100ns = 30ll * 10000000ll;
// 显示上限:两帧至少隔 30ms(≈33fps)。只在解码跑赢时间轴时才丢帧。
constexpr qint64 kMinFrameGap100ns = 30ll * 10000ll;

qint64 frameBytes(const QImage& img)
{
    return static_cast<qint64>(img.sizeInBytes());
}

// 冒烟/排障日志(与 engine_bridge.cpp 同一开关:SYNSO_DEBUG_LOG)
bool verboseLog()
{
    static const bool on = qEnvironmentVariableIsSet("SYNSO_DEBUG_LOG");
    return on;
}

}  // namespace

// ══════════════════ 出图提供者 ══════════════════

QImage VposterProvider::request(const QString& key, const QSize& requestedSize)
{
    // key 形如 "p12/3":斜杠后是换图用的版本号(QML 图像缓存按 URL 记),
    // 查表时剥掉,只看真正的帧键。
    const QString realKey = key.section('/', 0, 0);
    QImage img;
    {
        QMutexLocker lock(&m_mutex);
        const auto it = m_frames.constFind(realKey);
        // 反馈轮21#2:未命中给空图。旧实现回一张「16:9 + 大三角」的占位
        // ——QML 把它当真实画面量出比例记下,竖屏视频的卡被改成横屏;
        // 悬停换图的间隙它还一帧帧往外冒(满屏三角形)。
        if (it == m_frames.constEnd()) {
            if (verboseLog()) qDebug() << "[r21] provider MISS" << key;
            return QImage();
        }
        img = it.value();
    }
    if (verboseLog()) qDebug() << "[r21] provider hit" << key << img.width() << "x" << img.height()
                               << "req" << requestedSize.width();
    if (requestedSize.width() > 0 && img.width() > requestedSize.width())
        return img.scaledToWidth(requestedSize.width(), Qt::SmoothTransformation);
    return img;
}

QStringList VposterProvider::put(const QString& key, const QImage& image)
{
    QStringList evicted;
    QMutexLocker lock(&m_mutex);
    const auto old = m_frames.find(key);
    if (old != m_frames.end()) {
        m_bytes -= frameBytes(old.value());
        m_frames.erase(old);
        m_order.removeOne(key);
    }
    m_frames.insert(key, image);
    m_order.append(key);
    m_bytes += frameBytes(image);
    while (m_bytes > kFrameBudgetBytes && m_order.size() > 1) {
        const QString gone = m_order.takeFirst();
        const auto it = m_frames.find(gone);
        if (it == m_frames.end()) continue;
        m_bytes -= frameBytes(it.value());
        m_frames.erase(it);
        evicted.append(gone);
    }
    return evicted;
}

// ══════════════════ 工作线程 ══════════════════

#ifdef Q_OS_WIN

void VposterWorker::init()
{
    // 每线程各一次;MFStartup/MFShutdown 引用计数,与音频层互不干扰
    CoInitializeEx(nullptr, COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE);
    MFStartup(MF_VERSION, MFSTARTUP_FULL);
}

// 打开源读取器:启用视频处理(系统解码器输出直转 RGB32),可先定位。
bool VposterWorker::openReader(const QString& path, qint64 seekNs,
                               IMFSourceReader** reader,
                               quint32* w, quint32* h)
{
    *reader = nullptr;
    *w = *h = 0;
    const QString native = QDir::toNativeSeparators(path);

    IMFAttributes* attrs = nullptr;
    if (FAILED(MFCreateAttributes(&attrs, 1))) return false;
    attrs->SetUINT32(MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, TRUE);
    IMFSourceReader* rd = nullptr;
    // 直接按路径建读取器(URL 版,内部自开文件;中文/空格无碍——宽字符
    // 路径原样传入,不做百分号转义)
    const HRESULT hr = MFCreateSourceReaderFromURL(
        reinterpret_cast<LPCWSTR>(native.utf16()), attrs, &rd);
    attrs->Release();
    if (FAILED(hr)) return false;

    // 视频流输出固定 RGB32(视频处理已开,MF 负责转换)
    IMFMediaType* mt = nullptr;
    if (FAILED(MFCreateMediaType(&mt)) ||
        FAILED(mt->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video)) ||
        FAILED(mt->SetGUID(MF_MT_SUBTYPE, MFVideoFormat_RGB32)) ||
        FAILED(rd->SetCurrentMediaType(
            (DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM, nullptr, mt))) {
        if (mt) mt->Release();
        rd->Release();
        return false;
    }
    mt->Release();

    // 帧尺寸(竖屏视频 h > w,由真实帧推纵横比)
    IMFMediaType* cur = nullptr;
    if (SUCCEEDED(rd->GetCurrentMediaType(
            (DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM, &cur)) && cur) {
        UINT32 fw = 0, fh = 0;
        if (SUCCEEDED(MFGetAttributeSize(cur, MF_MT_FRAME_SIZE, &fw, &fh))) {
            *w = fw; *h = fh;
        }
        cur->Release();
    }
    if (*w == 0 || *h == 0) {
        rd->Release();
        return false;
    }

    if (seekNs > 0) {
        PROPVARIANT pos{};
        pos.vt = VT_I8;
        pos.hVal.QuadPart = seekNs;
        // 定位失败(个别容器不支持)不致命:从 0 读,首帧偏黑而已
        rd->SetCurrentPosition(kMediaTime100ns, pos);
        PropVariantClear(&pos);
    }
    *reader = rd;
    return true;
}

void VposterWorker::closeReader(IMFSourceReader* reader)
{
    if (reader) {
        reader->Flush((DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM);
        reader->Release();
    }
}

bool VposterWorker::seekToZero(IMFSourceReader* reader)
{
    if (!reader) return false;
    PROPVARIANT pos{};
    pos.vt = VT_I8;
    pos.hVal.QuadPart = 0;
    const HRESULT hr = reader->SetCurrentPosition(kMediaTime100ns, pos);
    PropVariantClear(&pos);
    return SUCCEEDED(hr);
}

// 读一帧 → QImage(处理负 stride 的底向上位图)。EOS/读失败返回 false。
// 「这一拍没有数据」(STREAMTICK / 无样本且未到流尾)不算失败:接着读
// 下一拍,直到拿到帧、撞到流尾或连续空读到上限(坏流不空转)。
bool VposterWorker::readFrame(IMFSourceReader* reader, quint32 w, quint32 h,
                              QImage* out, qint64* timestampNs)
{
    if (!reader) return false;
    constexpr int kMaxEmptyReads = 64;
    for (int empty = 0;; ++empty) {
        DWORD flags = 0;
        qint64 ts = 0;
        IMFSample* sample = nullptr;
        const HRESULT hr = reader->ReadSample(
            (DWORD)MF_SOURCE_READER_FIRST_VIDEO_STREAM, 0, nullptr, &flags, &ts, &sample);
        if (timestampNs) *timestampNs = ts;
        if (FAILED(hr)) return false;
        if (flags & MF_SOURCE_READERF_ENDOFSTREAM) {
            if (sample) sample->Release();
            return false;
        }
        if (flags & MF_SOURCE_READERF_ERROR) {
            if (sample) sample->Release();
            return false;
        }
        if (!sample) {
            if (empty + 1 >= kMaxEmptyReads) return false;
            continue;
        }

        bool ok = false;
        do {
            IMFMediaBuffer* buf = nullptr;
            if (FAILED(sample->ConvertToContiguousBuffer(&buf))) break;
            BYTE* data = nullptr;
            DWORD len = 0;
            if (FAILED(buf->Lock(&data, nullptr, &len))) { buf->Release(); break; }

            // 2D 接口给真实 stride(RGB32 常为负 = 底向上)
            LONG stride = LONG(w) * 4;
            BYTE* scan0 = data;
            IMF2DBuffer* b2d = nullptr;
            if (SUCCEEDED(buf->QueryInterface(IID_PPV_ARGS(&b2d)))) {
                LONG s2 = 0;
                if (SUCCEEDED(b2d->Lock2D(&scan0, &s2))) stride = s2;
            }

            if (stride < 0) {
                QImage flipped(int(w), int(h), QImage::Format_RGB32);
                for (quint32 row = 0; row < h; row++) {
                    memcpy(flipped.scanLine(int(row)),
                           scan0 + (LONG(h) - 1 - (LONG)row) * stride,
                           size_t(w) * 4);
                }
                *out = flipped.copy();
            } else {
                QImage wrapped(scan0, int(w), int(h), int(stride), QImage::Format_RGB32);
                *out = wrapped.copy();   // 拷贝脱离 MF 缓冲后再 Unlock
            }

            if (b2d) { b2d->Unlock2D(); b2d->Release(); }
            buf->Unlock();
            buf->Release();
            ok = !out->isNull();
        } while (false);
        sample->Release();
        return ok;
    }
}

void VposterWorker::emitFrame(qint64 id, bool hover, const QImage& img)
{
    if (!g_provider) return;   // 门面已在析构(退出中)
    // 缩到卡片显示尺寸的 2 倍再存(高 DPI 下仍够用),然后压进提供者
    const QImage scaled = img.width() > kFrameMaxWidth
        ? img.scaledToWidth(kFrameMaxWidth, Qt::SmoothTransformation) : img;
    const QString key = (hover ? QStringLiteral("h") : QStringLiteral("p"))
                        + QString::number(id);
    const QStringList evicted = g_provider->put(key, scaled);
    for (const QString& gone : evicted) {
        // 封面被存量上限淘汰:允许以后重新解码(否则滚回去的卡
        // 永远是空底)。悬停帧按需重取,不必记。
        if (gone.startsWith(QLatin1Char('p')))
            m_posterDone.remove(gone.mid(1).toLongLong());
    }
    emit frameReady(id, hover);
}

void VposterWorker::decodePoster(qint64 id, const QString& path)
{
    IMFSourceReader* reader = nullptr;
    quint32 w = 0, h = 0;
    if (!openReader(path, kPosterSeek100ns, &reader, &w, &h)) return;
    QImage img;
    // 个别容器定位后首帧仍空,读两帧兜底
    if (!readFrame(reader, w, h, &img, nullptr))
        readFrame(reader, w, h, &img, nullptr);
    // 极短视频(定位 1s 已过 EOF)重开从 0 读——用第 0 帧当封面
    if (img.isNull()) {
        closeReader(reader);
        reader = nullptr;
        if (openReader(path, 0, &reader, &w, &h))
            readFrame(reader, w, h, &img, nullptr);
    }
    if (verboseLog()) {
        qDebug() << "[r21] poster id" << id << (img.isNull() ? "FAILED" : "ok")
                 << img.width() << "x" << img.height();
    }
    if (!img.isNull()) emitFrame(id, false, img);
    closeReader(reader);
}

void VposterWorker::requestPoster(qint64 id, const QString& path)
{
    if (m_quitting.load()) return;
    if (m_posterDone.contains(id)) return;   // 帧库里有货(或已试过、解不出)
    m_posterDone.insert(id);
    m_posterQueue.enqueue({id, path});
    drainPosters();
}

// 反馈轮21#2:取封面一次只取一张,张与张之间看一眼「有没有悬停要
// 起播」——有就让出线程(预览循环的事件排在后面,马上轮到),剩下的
// 封面等预览收流后接着取。旧实现在信号槽里一口气把队列取空,滚动时
// 攒下的几百张封面把悬停起播堵在后面好几秒。
void VposterWorker::drainPosters()
{
    if (verboseLog()) qDebug() << "[r21] drain posters:" << m_posterQueue.size();
    while (!m_posterQueue.isEmpty()) {
        if (m_quitting.load() || hoverRequested()) return;
        const auto job = m_posterQueue.dequeue();
        decodePoster(job.first, job.second);
    }
}

// ── 悬停命令槽(GUI 线程写,工作线程读;全部受 m_cmdMutex 保护)──

void VposterWorker::requestHover(qint64 id, const QString& path)
{
    bool kick = false;
    {
        QMutexLocker lock(&m_cmdMutex);
        m_cmd.id = id;
        m_cmd.path = path;
        m_cmd.active = true;
        if (!m_inLoop) {
            m_inLoop = true;
            kick = true;
        }
    }
    if (kick) QMetaObject::invokeMethod(this, "hoverLoop", Qt::QueuedConnection);
}

void VposterWorker::releaseHover()
{
    QMutexLocker lock(&m_cmdMutex);
    m_cmd.active = false;
}

bool VposterWorker::hoverRequested() const
{
    QMutexLocker lock(&m_cmdMutex);
    return m_cmd.active;
}

void VposterWorker::shutdown()
{
    m_quitting.store(true);
    releaseHover();
}

void VposterWorker::hoverLoop()
{
    qint64 curId = 0;
    QString curPath;
    IMFSourceReader* reader = nullptr;
    quint32 w = 0, h = 0;
    bool openFailed = false;
    QElapsedTimer clock;
    qint64 baseTs = -1;     // 时钟起点对应的帧时间戳
    qint64 shownTs = -1;    // 上一张出画的帧时间戳
    QElapsedTimer runClock;
    int shown = 0;
    // 当前读取器的来历:是否从 0 开(没先定位到封面点)、开出来之后读到过几帧
    bool fromZero = false;
    int readerFrames = 0;
    qint64 emittedTs = -1;   // 最近一张真出画的帧时间戳(回卷不清:单帧片段比对用)

    for (;;) {
        HoverCmd cmd;
        {
            QMutexLocker lock(&m_cmdMutex);
            // 收流(或退出)的收尾与 requestHover 的「踢一脚」在同一把锁
            // 下判定:两者紧挨着发生也不会有请求落空。
            if (!m_cmd.active || m_quitting.load()) {
                m_inLoop = false;
                break;
            }
            cmd = m_cmd;
        }

        if (cmd.id != curId || cmd.path != curPath) {
            // 起播 / 切到另一只卡:换读取器,时间轴重新对齐
            closeReader(reader);
            reader = nullptr;
            curId = cmd.id;
            curPath = cmd.path;
            baseTs = -1;
            shownTs = -1;
            fromZero = false;
            readerFrames = 0;
            emittedTs = -1;
            openFailed = !openReader(curPath, kPosterSeek100ns, &reader, &w, &h);
            if (verboseLog()) {
                qDebug() << "[r21] preview open id" << curId << "ok" << !openFailed
                         << "size" << w << "x" << h;
            }
            if (!openFailed) runClock.start();
        }
        if (openFailed || !reader) {
            // 打不开(文件已删 / 无解码器 / 损坏):等命令变化,不空转
            QThread::msleep(120);
            continue;
        }

        qint64 ts = 0;
        QImage img;
        if (!readFrame(reader, w, h, &img, &ts)) {
            if (readerFrames == 0 && !fromZero) {
                // 反馈轮21#2(复测补):这只读取器是定位到封面点之后开的,头一
                // 次读就落空 = 定位本身失败(不到 1 秒的极短片段:定位越过片尾;
                // 个别容器不支持)。定位失败的读取器就此读废——之后每次读都报
                // 同一个错,原地回卷、先 Flush 再回卷都救不回来(实测)。旧逻辑
                // 只会在这只废读取器上转到收流:这类视频悬停一帧都不放。关掉,
                // 从 0 重开一次——短片段从头放。
                closeReader(reader);
                reader = nullptr;
                openFailed = !openReader(curPath, 0, &reader, &w, &h);
                fromZero = true;
                baseTs = -1;
                shownTs = -1;
                emittedTs = -1;
                if (verboseLog()) {
                    qDebug() << "[r21] preview reopen from 0 id" << curId << "ok" << !openFailed;
                }
                continue;
            }
            if (readerFrames == 0) {
                // 定位开、从 0 开都读不出一帧:没有这种编码的解码器(如未装
                // HEVC 扩展)/ 流坏了。关掉等命令变化,不在坏流上空转。
                closeReader(reader);
                reader = nullptr;
                openFailed = true;
                if (verboseLog()) qDebug() << "[r21] preview undecodable id" << curId;
                continue;
            }
            // 播到头(EOS):回卷;回卷也失败(流坏了)就关掉等命令变化
            if (!seekToZero(reader)) {
                closeReader(reader);
                reader = nullptr;
                openFailed = true;
                continue;
            }
            baseTs = -1;
            shownTs = -1;
            QThread::msleep(150);   // 回卷生效前的读别空转
            continue;
        }
        ++readerFrames;

        if (baseTs < 0) {
            clock.start();
            baseTs = ts;
        }
        // 节奏按帧的呈现时间戳走 = 真实速度。旧实现每帧固定睡 90ms:
        // 30fps 的片子被拖成 ~0.37 倍速,看着就是「不播 / 卡住」。
        const qint64 waitMs = (ts - baseTs) / 10000 - clock.elapsed();
        if (waitMs > 0) {
            // 跑在时间轴前面才按显示上限丢帧;解码追不上就不丢、尽快播
            if (shownTs >= 0 && ts - shownTs < kMinFrameGap100ns) continue;
            // 分段睡(收流/切换最多睡这么久就被看到),睡完出手里这一帧
            QThread::msleep(static_cast<unsigned>(qMin<qint64>(waitMs, 120)));
            {
                QMutexLocker lock(&m_cmdMutex);
                // 睡的这一会儿命令变了(收流 / 切到别的卡):这帧不出
                if (!m_cmd.active || m_cmd.id != curId) continue;
            }
        }
        if (shown == 0 && verboseLog()) {
            qDebug() << "[r21] preview first frame id" << curId << ts << "100ns";
        }
        if (ts == emittedTs) {
            // 回卷后又读到刚出过画的那一帧(只有一帧的片段):画面已经是它,
            // 不重发——否则悬停期间每 180ms 白换一次图。按一拍的间隔再读。
            QThread::msleep(30);
            continue;
        }
        shownTs = ts;
        emittedTs = ts;
        ++shown;
        emitFrame(curId, true, img);
        if (ts - baseTs >= kPreviewSpan100ns) {
            // 开头 30s 放完:回卷续播
            seekToZero(reader);
            baseTs = -1;
            shownTs = -1;
        }
    }
    closeReader(reader);
    if (verboseLog()) {
        qDebug() << "[r21] preview loop exited: id" << curId << "frames" << shown
                 << (runClock.isValid() ? "span ms" : "") << (runClock.isValid() ? runClock.elapsed() : 0);
    }
    // 预览期间攒下的封面接着取(事件循环里排着的 requestPoster 也会取,
    // 这里补一脚,免得队列里只剩「排过队但没再收到请求」的那些)。
    if (!m_posterQueue.isEmpty() && !m_quitting.load())
        QMetaObject::invokeMethod(this, "drainPosters", Qt::QueuedConnection);
}

#else   // !Q_OS_WIN:占位实现(提供者恒出空图 = QML 画深色底)

void VposterWorker::init() {}
void VposterWorker::requestPoster(qint64, const QString&) {}
void VposterWorker::drainPosters() {}
void VposterWorker::hoverLoop() {}
void VposterWorker::requestHover(qint64, const QString&) {}
void VposterWorker::releaseHover() {}
bool VposterWorker::hoverRequested() const { return false; }
void VposterWorker::shutdown() {}

#endif

// ══════════════════ GUI 门面 ══════════════════

namespace {
class VposterImageProvider : public QQuickImageProvider {
public:
    explicit VposterImageProvider(VposterProvider* src)
        : QQuickImageProvider(QQuickImageProvider::Image), m_src(src) {}
    QImage requestImage(const QString& id, QSize* size, const QSize& req) override {
        const QImage img = m_src->request(id, req);
        if (size) *size = img.size();
        return img;
    }
private:
    VposterProvider* m_src;
};
}  // namespace

VideoPreview::VideoPreview(QObject* parent) : QObject(parent)
{
    m_provider = new VposterProvider();
    g_provider = m_provider;
    m_worker = new VposterWorker();          // 无 parent:moveToThread 接管
    m_worker->moveToThread(&m_thread);
    connect(&m_thread, &QThread::started, m_worker, &VposterWorker::init);
    connect(&m_thread, &QThread::finished, m_worker, &QObject::deleteLater);
    // 工作线程的帧信号转投到 GUI 线程的门面(跨线程自动排队)
    connect(m_worker, &VposterWorker::frameReady,
            this, &VideoPreview::frameReady);
    m_thread.start();
    // 确保 COM/MF 在工作线程就绪后再接活
    QMetaObject::invokeMethod(m_worker, "init", Qt::BlockingQueuedConnection);
}

VideoPreview::~VideoPreview()
{
    // 反馈轮21#2:收流走线程安全的命令槽(旧实现用排队调用 hoverStop
    // ——预览循环独占事件循环期间它永远执行不到,循环停不下来)。
    // 循环和封面队列看到退出标记后各自收尾,线程的事件循环才处理 quit。
    if (m_worker) m_worker->shutdown();
    m_thread.quit();
    m_thread.wait(3000);
    g_provider = nullptr;
}

QQuickImageProvider* VideoPreview::takeProvider()
{
    return new VposterImageProvider(m_provider);
}

void VideoPreview::requestPoster(qint64 id, const QString& path)
{
    QMetaObject::invokeMethod(m_worker, "requestPoster",
                              Qt::QueuedConnection,
                              Q_ARG(qint64, id), Q_ARG(QString, path));
}

void VideoPreview::hoverStart(qint64 id, const QString& path)
{
    m_worker->requestHover(id, path);
}

void VideoPreview::hoverStop()
{
    m_worker->releaseHover();
}

}  // namespace synso
