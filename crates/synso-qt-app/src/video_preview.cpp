#include "video_preview.h"

#include <QDir>
#include <QMap>
#include <QPainter>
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

// 提供者单例指针(本编译单元私有):工作线程压帧、QML 图像线程取帧
static VposterProvider* g_provider = nullptr;

// SourceReader 定位用的时间格式 GUID:全零 = 100 纳秒单位(文档口径;
// SDK 的 GUID_NULL 带 IID 包装,与 REFGUID 形参匹配不上)
static const GUID kMediaTime100ns = {};

// ══════════════════ 出图提供者 ══════════════════

static QImage makePlaceholder(const QSize& requestedSize)
{
    // 深色 16:9 底 + 中央浅色 ▶:封面取不到(无解码器/损坏)时的样子
    const int w = qBound(120, requestedSize.width() > 0 ? requestedSize.width() : 220, 640);
    const int h = qMax(68, int(w * 9 / 16));
    QImage img(w, h, QImage::Format_RGB32);
    img.fill(QColor(0x23, 0x2d, 0x38));
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing);
    p.setBrush(QColor(0x9f, 0xb3, 0xc8));
    p.setPen(Qt::NoPen);
    const qreal cx = w / 2.0, cy = h / 2.0, r = qMin(w, h) * 0.16;
    QPolygonF tri;
    tri << QPointF(cx - r * 0.7, cy - r) << QPointF(cx - r * 0.7, cy + r)
        << QPointF(cx + r, cy);
    p.drawPolygon(tri);
    p.end();
    return img;
}

QImage VposterProvider::request(const QString& key, const QSize& requestedSize)
{
    // key 形如 "p12/3":斜杠后是换图用的版本号(QML 图像缓存按 URL 记),
    // 查表时剥掉,只看真正的帧键
    const QString realKey = key.section('/', 0, 0);
    QImage img;
    {
        QMutexLocker lock(&m_mutex);
        const auto it = m_frames.constFind(realKey);
        if (it == m_frames.constEnd()) return makePlaceholder(requestedSize);
        img = it.value();
    }
    if (requestedSize.width() > 0 && img.width() > requestedSize.width())
        return img.scaledToWidth(requestedSize.width(), Qt::SmoothTransformation);
    return img;
}

void VposterProvider::put(const QString& key, const QImage& image)
{
    QMutexLocker lock(&m_mutex);
    m_frames.insert(key, image);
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

// 读一帧 → QImage(处理负 stride 的底向上位图);EOS/失败返回 false。
bool VposterWorker::readFrame(IMFSourceReader* reader, quint32 w, quint32 h,
                              QImage* out, qint64* timestampNs)
{
    if (!reader) return false;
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
    if (!sample) return false;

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

void VposterWorker::emitFrame(qint64 id, bool hover, const QImage& img)
{
    // 压进提供者(持锁,线程安全),再发信号让 GUI 侧 bump 版本换图
    const QImage scaled = img.width() > 440
        ? img.scaledToWidth(440, Qt::SmoothTransformation) : img;
    if (g_provider) {
        const QString key = (hover ? QStringLiteral("h") : QStringLiteral("p"))
                            + QString::number(id);
        g_provider->put(key, scaled);
    }
    emit frameReady(id, hover);
}

void VposterWorker::requestPoster(qint64 id, const QString& path)
{
    if (m_posterDone.contains(id)) return;   // 本会话只取一次
    m_posterDone.insert(id);
    m_posterQueue.enqueue({id, path});

    // 悬停循环阻塞本线程的事件循环,poster 与 hover 天然串行
    while (!m_posterQueue.isEmpty()) {
        const auto job = m_posterQueue.dequeue();
        IMFSourceReader* reader = nullptr;
        quint32 w = 0, h = 0;
        if (openReader(job.second, 1 * 10000000LL, &reader, &w, &h)) {
            QImage img;
            // 个别容器定位后首帧仍空,读两帧兜底
            if (!readFrame(reader, w, h, &img, nullptr))
                readFrame(reader, w, h, &img, nullptr);
            // 极短视频(定位 1s 已过 EOF)重开从 0 读——用第 0 帧当封面
            if (img.isNull()) {
                closeReader(reader);
                reader = nullptr;
                if (openReader(job.second, 0, &reader, &w, &h))
                    readFrame(reader, w, h, &img, nullptr);
            }
            if (!img.isNull()) emitFrame(job.first, false, img);
            closeReader(reader);
        }
    }
}

void VposterWorker::hoverStart(qint64 id, const QString& path)
{
    m_hoverActive = false;   // 若上一循环还在(理论上不该有),让它退

    IMFSourceReader* reader = nullptr;
    quint32 w = 0, h = 0;
    if (!openReader(path, 0, &reader, &w, &h)) return;

    // 预览节奏 ~11fps;30s 上限后回卷循环("播放简短内容")
    const qint64 spanNs = 30LL * 10000000LL;
    m_hoverActive = true;
    while (m_hoverActive) {
        qint64 ts = 0;
        QImage img;
        if (readFrame(reader, w, h, &img, &ts)) {
            emitFrame(id, true, img);
            if (ts > spanNs) {
                // 回卷:PROPVariant 0
                PROPVARIANT pos{};
                pos.vt = VT_I8;
                pos.hVal.QuadPart = 0;
                reader->SetCurrentPosition(kMediaTime100ns, pos);
                PropVariantClear(&pos);
            }
        } else {
            // EOS/读失败:回卷续播;回卷失败(流坏了)就收工
            PROPVARIANT pos{};
            pos.vt = VT_I8;
            pos.hVal.QuadPart = 0;
            const HRESULT hr = reader->SetCurrentPosition(kMediaTime100ns, pos);
            PropVariantClear(&pos);
            if (FAILED(hr)) break;
            QThread::msleep(200);   // 回卷生效前的 EOS 读别空转烧 CPU
            continue;
        }
        QThread::msleep(90);
    }
    closeReader(reader);
}

void VposterWorker::hoverStop()
{
    m_hoverActive = false;   // 循环最多 ~90ms 内退出
}

#else   // !Q_OS_WIN:占位实现,provider 恒出深色占位图

void VposterWorker::init() {}
void VposterWorker::requestPoster(qint64, const QString&) {}
void VposterWorker::hoverStart(qint64, const QString&) {}
void VposterWorker::hoverStop() {}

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
    QMetaObject::invokeMethod(m_worker, "hoverStop", Qt::QueuedConnection);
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
    QMetaObject::invokeMethod(m_worker, "hoverStart",
                              Qt::QueuedConnection,
                              Q_ARG(qint64, id), Q_ARG(QString, path));
}

void VideoPreview::hoverStop()
{
    QMetaObject::invokeMethod(m_worker, "hoverStop", Qt::QueuedConnection);
}

}  // namespace synso
