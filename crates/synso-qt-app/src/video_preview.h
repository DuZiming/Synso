#pragma once
#include <QObject>
#include <QImage>
#include <QMutex>
#include <QMap>
#include <QThread>
#include <QQueue>
#include <QSet>
#include <QPair>
#include <atomic>

// 反馈轮20#2:视频瀑布流的封面/悬停预览。
// Media Foundation SourceReader 拉帧(本机 Qt 无 multimedia 模块,与音频
// 层同一套系统解码器):封面 = 定位到 1s 取一帧;悬停 = 从 0s 起按
// ~11fps 连续读帧,读到 EOS/30s 回卷循环,直到鼠标移开。
// 全部解码在独立工作线程;帧经 QQuickImageProvider("vposter") 出图,
// QML 侧 URL 形如 image://vposter/h<id>/<版本> 换帧。

class QQuickImageProvider;

// MF 接口前置声明(全局作用域,与 mfreadwrite.h 的真实类型一致)
struct IMFSourceReader;

namespace synso {

// 出图提供者:请求线程是 QML 的图像加载线程,映射表全程持锁。
class VposterProvider {
public:
    // key 形如 "p12"(封面)/"h12"(悬停帧);未命中返回深色占位图
    QImage request(const QString& key, const QSize& requestedSize);
    void put(const QString& key, const QImage& image);   // 工作线程调用

private:
    QMutex m_mutex;
    QMap<QString, QImage> m_frames;
};

// 工作线程对象:事件循环里跑排到的任务(封面队列/悬停循环)。
class VposterWorker : public QObject {
    Q_OBJECT
public slots:
    void init();                                     // 线程内:COM + MFStartup
    void requestPoster(qint64 id, const QString& path);
    void hoverStart(qint64 id, const QString& path);
    void hoverStop();

signals:
    void frameReady(qint64 id, bool hover);

private:
    bool openReader(const QString& path, qint64 seekNs,
                    IMFSourceReader** reader, quint32* w, quint32* h);
    void closeReader(IMFSourceReader* reader);
    bool readFrame(IMFSourceReader* reader, quint32 w, quint32 h,
                   QImage* out, qint64* timestampNs);
    void emitFrame(qint64 id, bool hover, const QImage& img);

    QQueue<QPair<qint64, QString>> m_posterQueue;   // 待取封面
    QSet<qint64> m_posterDone;                      // 本会话已取过(去重)
    std::atomic<bool> m_hoverActive{false};
    QString m_hoverPath;                            // 当前悬停(供中断后重启)
};

// GUI 线程门面:Q_INVOKABLE 入口 + 帧信号 + provider 移交。
class VideoPreview : public QObject {
    Q_OBJECT
public:
    explicit VideoPreview(QObject* parent = nullptr);
    ~VideoPreview() override;

    Q_INVOKABLE void requestPoster(qint64 id, const QString& path);
    Q_INVOKABLE void hoverStart(qint64 id, const QString& path);
    Q_INVOKABLE void hoverStop();

    // 注册进 QML 引擎后所有权转移;内部仍持有裸指针供压帧
    QQuickImageProvider* takeProvider();

signals:
    void frameReady(qint64 id, bool hover);

private:
    VposterProvider* m_provider = nullptr;
    VposterWorker* m_worker = nullptr;
    QThread m_thread;
};

}  // namespace synso
