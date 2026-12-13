#pragma once
#include <QObject>
#include <QString>
#include <QList>
#include <atomic>
#include "synso_ffi.h"
#include "video_preview.h"

// EngineBridge: the single C++ wrapper over the Rust FFI.
// Owns the engine handle; receives Rust events on a background thread
// and re-emits them as Qt signals on the main thread (via QueuedConnection).

struct IMFMediaEngine;   // mfmediaengine.h(仅在 cpp 引入,头文件不拉 Windows 头)

class EngineBridge : public QObject {
    Q_OBJECT
    Q_PROPERTY(qint64 totalFiles READ totalFiles NOTIFY statsChanged)
    Q_PROPERTY(qint64 totalDirs READ totalDirs NOTIFY statsChanged)
    Q_PROPERTY(QString totalBytesText READ totalBytesText NOTIFY statsChanged)
    Q_PROPERTY(QString hashPercentText READ hashPercentText NOTIFY statsChanged)
    Q_PROPERTY(QString lastScanText READ lastScanText NOTIFY statsChanged)
    // Hash coverage counters for the status-bar detail popup.
    Q_PROPERTY(qint64 hashedFirst READ hashedFirst NOTIFY statsChanged)
    Q_PROPERTY(qint64 hashedFull READ hashedFull NOTIFY statsChanged)
    Q_PROPERTY(qint64 hashSkipped READ hashSkipped NOTIFY statsChanged)

public:
    static EngineBridge* instance();

    explicit EngineBridge(QObject* parent = nullptr);
    ~EngineBridge() override;

    void open(const QString& dbPath);

    Q_INVOKABLE void scanStart();
    Q_INVOKABLE void dedupStart();

    // Moves files to the OS recycle bin; returns the count actually
    // deleted (-1 on engine error). Emits filesChanged() so list models
    // reload (delete_to_trash updates the hot index synchronously but
    // emits no engine event).
    Q_INVOKABLE int deleteToTrash(const QList<qint64>& ids);

    // Expose raw handle for DedupModel etc. (calls C API directly)
    SynsoEngineHandle* handle() const { return m_handle; }

    // C API wrappers (called from FileModel etc.)
    SynsoBrowseResult browse(const QByteArray& scopeJson, int sortKey,
                              bool sortDesc, int offset, int limit);
    // sortKey < 0 = relevance.
    SynsoBrowseResult search(const QString& query, const QString& scopeJson,
                              int sortKey, bool sortDesc, int offset, int limit);
    void freeBrowseResult(SynsoBrowseResult* result);
    int64_t* railCounts();
    void freeRailCounts(int64_t* counts);

    // Capacity tree (JSON string, caller frees with synso_free_string)
    QByteArray capacityTree(const QString& rootPath, int depth);
    void freeString(char* s);

    // QML-invokable capacity tree: an owned QString copy (the C string
    // is freed inside) — QByteArray returns don't parse as JSON in QML.
    Q_INVOKABLE QString capacityTreeJson(const QString& rootPath, int depth);

    // Stats properties
    qint64 totalFiles() const { return m_stats.files; }
    qint64 totalDirs() const { return m_stats.dirs; }
    QString totalBytesText() const;
    QString hashPercentText() const;
    QString lastScanText() const;
    qint64 hashedFirst() const { return m_stats.hashed_first; }
    qint64 hashedFull() const { return m_stats.hashed_full; }
    qint64 hashSkipped() const { return m_stats.hash_skipped; }

    // Fixed volumes + index coverage (JSON array; Task 1's
    // synso_volume_list). Owned QString copy — the C string is freed.
    Q_INVOKABLE QString volumeListJson();
    // 反馈轮15#9:异步版——同步查卷遇掉线网络卷会卡死 GUI 数秒;
    // 结果经 volumeListReady 信号回 GUI 线程。
    Q_INVOKABLE void volumeListAsync();

    // Settings round-trip (Task 1's synso_settings_get/set; the JSON is
    // the core Settings serde shape). set returns 0=ok 1=bad JSON
    // 2=store error -1=bad handle. Scan scope applies live for the NEXT
    // scan (volumes/exclusions/inclusions newline-joined).
    Q_INVOKABLE QString settingsGetJson();
    Q_INVOKABLE int settingsSetJson(const QString& json);
    Q_INVOKABLE int applyScanOptions(const QString& volumesNl, const QString& exclusionsNl,
                                     const QString& inclusionsNl);

    // Quick-search window support: the engine's query parse as JSON
    // (modifier chips), and open/reveal/copy keyed by file id (absolute
    // paths resolved engine-side). Openers no-op silently when the id
    // is dead or unresolvable.
    Q_INVOKABLE QString parsePreview(const QString& query);
    Q_INVOKABLE void quickOpen(qint64 id);
    Q_INVOKABLE void quickReveal(qint64 id);
    Q_INVOKABLE void quickCopyPath(qint64 id);

    // Callable from QML (the status bar's popup + timer refresh).
    Q_INVOKABLE void refreshStats();

    // 反馈轮6#2:五联分类计数(全部/图片/视频/音频/文档)——synso_
    // rail_counts 的一次 QML 可调用包装,左栏各类角标用。
    Q_INVOKABLE QList<qint64> railCountsList();

    // 反馈轮8#2:同一组计数,但统计对象是"当前搜索的匹配集"——查询
    // 生效时左栏角标显示各类型搜到了多少,清空搜索后回落全库计数。
    Q_INVOKABLE QList<qint64> searchCountsList(const QString& query);

    // 反馈轮6#5:物理硬盘 → 分区映射(JSON:[{name,size,partitions:
    // ["C:\\",…]}])。首次调用为空并异步启动 PowerShell 采集,完成后
    // diskMapReady 再发;容量图据此画"第一环=硬盘,第二环=分区"。
    Q_INVOKABLE QString diskMapJson();
    void ensureDiskMapFetched();

    // 反馈轮7#1:把一个 QML Window 确定性提到前台(AttachThreadInput +
    // SetForegroundWindow)。快捷窗从全局钩子唤起时拿不到前台权,纯
    // requestActivate 会被 Windows 拒绝——键盘输入因此落不进输入框。
    Q_INVOKABLE void forceForeground(QObject* win);

    // 反馈轮13#5:单流音频(反馈轮16#2 起底层为 Media Foundation,
    // 本机 Qt 未装 multimedia 模块,MF 走系统解码器:mp3/aac/m4a/
    // flac/wav/wma 开箱,ogg/opus 视系统已装的媒体扩展)。换曲=停旧
    // 播新;打开/播放失败发 audioPlayFailed(path),QML 清"当前播放"
    // 状态——不再"播了上一首能播的"。
    Q_INVOKABLE void audioPlay(const QString& path);
    Q_INVOKABLE void audioPause();
    Q_INVOKABLE bool audioResume();
    Q_INVOKABLE void audioStop();
    Q_INVOKABLE bool audioIsPlaying();

    // MF 引擎懒建(音频首播时);MF 工作线程事件排队回 GUI 线程的入口
    // (由 cpp 内的 IMFMediaEngineNotify 通知对象调用)。
    bool ensureMfEngine();
    void mfEvent(quint32 event, quintptr param1);

    // 反馈轮20#2:视频瀑布流封面/悬停预览(MF SourceReader 拉帧,独立
    // 工作线程,经 image://vposter 提供者出图)。requestPoster 每文件
    // 每会话只解码一次;hoverStart 起播、hoverStop 收流。
    Q_INVOKABLE void videoRequestPoster(qint64 id, const QString& path);
    Q_INVOKABLE void videoHoverStart(qint64 id, const QString& path);
    Q_INVOKABLE void videoHoverStop();
    // main.cpp 注册用:engine.addImageProvider("vposter", …)
    // 返回基类指针:QQmlEngine::addImageProvider 的形参类型,免拉 Quick 头
    class QQmlImageProviderBase* takeVposterProvider();

signals:
    void statsChanged();
    void scanFinished(qint64 files, qint64 dirs);
    void scanProgress(qint64 done, qint64 total);
    /// 反馈轮16#5:扫描失败此前只 qWarning(用户全然不知,还以为点了
    /// 没反应)——补发信号,QML 给出可见的失败文案。
    void scanFailed(const QString& message);
    void dedupFinished(qint64 groups);
    void filesChanged();
    /// 音频 open/play 失败(格式不支持等)——QML 清"当前播放"状态。
    void audioPlayFailed(const QString& path);
    /// 异步卷列表(反馈轮15#9)就绪,payload 同 volumeListJson。
    void volumeListReady(const QString& json);
    /// Double-Ctrl summon (event 6) — the quick window shows on it.
    void quickInvoke();
    /// 物理硬盘→分区映射就绪(异步 PowerShell 采集完成)。
    void diskMapReady();
    /// 反馈轮20#2:一帧就绪(id + 是否悬停帧)——QML 换 image://vposter
    /// URL 的版本号出图。
    void videoFrameReady(qint64 id, bool hover);

private:
    static void onRustEvent(int32_t type, const char* payload);

    SynsoEngineHandle* m_handle = nullptr;
    friend class DedupModel;
    SynsoLibraryStatsC m_stats = {};
    QString m_diskMapJson;          // async-filled, see diskMapJson()
    QString m_audioPath;            // 反馈轮14#3:resume 兜底重开用
    bool m_diskMapFetched = false;
    // 反馈轮16#5:refreshStats 异步化后的在飞标记(防定时器堆积)
    std::atomic<bool> m_statsBusy{false};
    // 反馈轮16#2:Media Foundation 引擎(懒建,Shutdown 后置空重建)
    IMFMediaEngine* m_mfEngine = nullptr;
    // 反馈轮20#2:视频封面/预览(懒建,含工作线程与出图提供者)
    class synso::VideoPreview* m_videoPreview = nullptr;
    synso::VideoPreview* videoPreview();
};
