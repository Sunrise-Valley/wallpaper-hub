/* 视频 0 拷贝：进程内 VAAPI 解码 → 导出 dmabuf（供 EGL 当贴图导入）。
 *
 * 为什么这半边是 C：`AVCodecContext` / `AVHWFramesContext` 的字段布局随 ffmpeg 版本变，
 * 手抄进 Rust 既长又无法校验；放在 C 里由真头文件（无 root 提的 dev 包）保证，
 * Rust 侧只看到一个 5 函数的稳定 ABI。
 *
 * 2026-10 实测踩到的两个坑（都写进 docs/NEXT-STEPS.md 了）：
 *   1. `cc->hw_device_ctx` 和 `cc->hw_frames_ctx` **两条都要给**，只给 frames 会
 *      "Failed setup for format vaapi: hwaccel initialisation returned error" 后**静默退化成软件解码**；
 *   2. `av_hwframe_map` 之前必须把 `dst->format` 设成 `AV_PIX_FMT_DRM_PRIME`，
 *      不设的话它会按 sw_format 映射成**普通内存**，`data[0]` 是像素而不是 AVDRMFrameDescriptor
 *      （读出来是一堆像 ASCII 的垃圾值，很容易误判成"描述符布局算错了"）。
 */
#ifndef WV_AV_DECODE_H
#define WV_AV_DECODE_H

#ifdef __cplusplus
extern "C" {
#endif

/* 一帧 dmabuf 的描述：NV12 ⇒ 2 个平面（R8=Y，GR88=UV），同 fd 不同 offset/pitch/modifier */
typedef struct {
    int width, height;          /* 解码尺寸（源） */
    int nb_planes;              /* NV12 ⇒ 2（超过 2 只取前 2） */
    int fd[2];
    unsigned int fourcc[2];
    unsigned int offset[2];
    unsigned int pitch[2];
    unsigned long long modifier[2];
    int colorspace;             /* AVCOL_SPC_*（1=BT.709, 5=BT.601, 6=BT.601 变体…） */
    int color_range;            /* AVCOL_RANGE_*（1=有限范围 MPEG，2=全范围 JPEG） */
} wv_frame;

typedef struct WvDecoder WvDecoder;

/* 打开并起硬解；失败返回 NULL 并往 err 写原因 */
WvDecoder *wv_open(const char *path, char *err, int errlen);
void wv_close(WvDecoder *d);

/* 解出下一帧：1 = 拿到（out 填好）；0 = 没拿到（EOF 已回绕或需要更多包）；<0 = 出错 */
int wv_next(WvDecoder *d, wv_frame *out, char *err, int errlen);

/* 画完/swap 之后调：解映射，让解码器能复用这张 surface
 * （一定要等 GPU 真的用完再调，否则下帧会覆盖正在采样的内容） */
void wv_release(WvDecoder *d);

double wv_fps(WvDecoder *d);
int wv_hw(WvDecoder *d);        /* 1 = 真走的 VAAPI 硬解 */
const char *wv_hw_err(WvDecoder *d);  /* 没走成硬解的原因（空串 = 没出错） */

/* ── `.tex` 内嵌 MP4 视频贴图：内存里的 MP4 → RGBA 帧（优先 VAAPI 硬解，失败回退软件） ──
 * 与上面视频壁纸的 0 拷贝路无关：贴图需要 CPU 侧 RGBA 供逐帧 glTexSubImage2D。
 * 输入字节由调用方持有到 wv_vtex_close 之后（用自定义 AVIO 从内存读，不落盘）。 */
typedef struct WvVideoTex WvVideoTex;

/* 解析内存里的 MP4；失败返回 NULL 并写 err。默认优先尝试 VAAPI，设备/格式不可用则用软件解码。 */
WvVideoTex *wv_vtex_open(const unsigned char *data, int len, char *err, int errlen);
/* 同 wv_vtex_open，但 allow_hw=0 强制软件解码（硬解传输失败时的运行时回退用）。 */
WvVideoTex *wv_vtex_open_mode(const unsigned char *data, int len, int allow_hw,
                              char *err, int errlen);
/* 1 = 最近解出的帧走的是 VAAPI 硬解；0 = 软件 */
int wv_vtex_hw(WvVideoTex *v);
void wv_vtex_close(WvVideoTex *v);
/* 流信息；成功返回 0。frames 来自容器 nb_frames，缺省按 duration×fps 估算 */
int wv_vtex_info(WvVideoTex *v, int *width, int *height, double *fps, int *frames,
                 double *duration);
/* 解下一帧 RGBA（调用方分配 width*height*4 缓冲）；到末尾自动回绕到开头。
 * 返回 1 = 拿到一帧，<0 = 出错；pts_time 单位秒（未知时写 -1） */
int wv_vtex_next(WvVideoTex *v, unsigned char *rgba_out, double *pts_time,
                 char *err, int errlen);
/* 跳到 time_sec 附近（不晚于该时刻的关键帧）；返回 0 = 成功 */
int wv_vtex_seek(WvVideoTex *v, double time_sec, char *err, int errlen);

#ifdef __cplusplus
}
#endif
#endif /* WV_AV_DECODE_H */
