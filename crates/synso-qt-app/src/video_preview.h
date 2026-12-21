#pragma once
#include <QObject>
#include <QImage>
#include <QMutex>
#include <QHash>
#include <QList>
#include <QStringList>
#include <QThread>
#include <QQueue>
#include <QSet>
#include <QPair>
#include <atomic>

// 反馈轮20#2:视频瀑布流的封面/悬停预览。
// Media Foundation SourceReader 拉帧(本机 Qt 无 multimedia 模块,与音频
// 层同一套系统解码器):封面 = 定位到 1s 取一帧;悬停 = 从 0s 起连续
// 读帧,按帧的呈现时间戳以真实速度出画(显示上限 ~33fps),读到 EOS 或
// 满 30s 回卷,直到鼠标移开。
// 全部解码在独立工作线程;帧经 QQuickImageProvider("vposter") 出图,
// QML 侧 URL 形如 image://vposter/h<id>/<版本> 换帧。
//
// 反馈轮21#2(用户:悬停老是闪 / 不播 / 满屏三角形 / 竖屏卡变横屏):
// - 提供者未命中返回空图,不再画「16:9 + 大三角」的占位——那张占位
//   曾被 QML 当成真实画面量出比例,竖屏视频的卡因此被改成横屏;
//   占位改由 QML 画(深色底 + 唯一一枚 ▶)。
// - 起播/收流改走「命令槽」(互斥保护的共享状态),不再经事件循环排队:
//   预览循环独占本线程的事件循环,排队的 hoverStop 永远轮不到执行——
//   第一次悬停之后循环再也停不下来,之后的封面请求和新的悬停全堵在
//   队列里(卡面永远是占位、再悬停也不播)。
// - 节奏按时间戳走。旧实现每帧固定睡 90ms,30fps 的片子被拖成
//   ~0.37 倍速。
// - 帧库有存量上限(按字节),超出按存入先后淘汰;被淘汰的封面允许
//   重新解码(否则滚回去的卡永远是空底)。

class QQuickImageProvider;

// MF 接口前置声明(全局作用域,与 mfreadwrite.h 的真实类型一致)
struct IMFSourceReader;

namespace synso {

// 出图提供者:请求线程是 GUI 线程(视频帧同步取),映射表全程持锁。
class VposterProvider {
public:
    // key 形如 "p12/3"(封面)/ "h12/7"(悬停帧):斜杠后是换图用的版本
    // 号,查表前剥掉。未命中返回空 QImage —— 调用方(QML)在帧到货
    // 之前不会来取,所以空图只在「封面被淘汰后重进视口」这类角落出现。
    QImage request(const QString& key, const QSize& requestedSize);
    // 工作线程调用:存入/替换一帧;返回因存量上限被淘汰的 key。
    QStringList put(const QString& key, const QImage& image);

private:
    QMutex m_mutex;
    QHash<QString, QImage> m_frames;
    QList<QString> m_order;      // 存入先后(旧在前),淘汰从头取
    qint64 m_bytes = 0;
};

// 工作线程对象:事件循环里跑排到的任务(封面 / 悬停预览循环)。
class VposterWorker : public QObject {
    Q_OBJECT
public:
    // ── GUI 线程直接调用(线程安全,不经事件循环)──
    // 起播(或切到另一只卡)/ 收流。只写互斥保护的命令槽;循环每帧
    // 重读它。起播的「踢一脚」与循环退出的收尾在同一把锁下判定,
    // 收流与起播紧挨着发生也不会丢请求。
    void requestHover(qint64 id, const QString& path);
    void releaseHover();
    bool hoverRequested() const;       // 取封面的间隙查询:悬停优先
    void shutdown();                   // 退出:收流 + 让封面队列停止取活

public slots:
    void init();                                     // 线程内:COM + MFStartup
    void requestPoster(qint64 id, const QString& path);
    void drainPosters();                             // 把封面队列取空(悬停插队时让出)
    void hoverLoop();                                // 预览循环,直到收流

signals:
    void frameReady(qint64 id, bool hover);

private:
    bool openReader(const QString& path, qint64 seekNs,
                    IMFSourceReader** reader, quint32* w, quint32* h);
    void closeReader(IMFSourceReader* reader);
    bool readFrame(IMFSourceReader* reader, quint32 w, quint32 h,
                   QImage* out, qint64* timestampNs);
    static bool seekToZero(IMFSourceReader* reader);
    void emitFrame(qint64 id, bool hover, const QImage& img);
    void decodePoster(qint64 id, const QString& path);

    struct HoverCmd {
        qint64 id = 0;
        QString path;
        bool active = false;
    };
    mutable QMutex m_cmdMutex;
    HoverCmd m_cmd;                      // 受 m_cmdMutex 保护
    bool m_inLoop = false;               // 受 m_cmdMutex 保护
    std::atomic<bool> m_quitting{false};

    QQueue<QPair<qint64, QString>> m_posterQueue;   // 待取封面(工作线程)
    QSet<qint64> m_posterDone;                      // 帧库里有货的封面(工作线程)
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
