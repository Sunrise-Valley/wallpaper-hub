/* 见 av_decode.h 的说明。 */
#include "av_decode.h"

#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/hwcontext.h>
#include <libavutil/hwcontext_drm.h>
#include <libavutil/pixdesc.h>
#include <libavutil/pixfmt.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct WvDecoder {
    AVFormatContext *fmt;
    AVCodecContext *cc;
    AVBufferRef *device;
    AVBufferRef *frames;
    AVPacket *pkt;
    AVFrame *frame;     /* 解码出来的（VAAPI） */
    AVFrame *mapped;    /* map 成 DRM_PRIME 的 */
    int video_stream;
    int hw;
    int eof;            /* 需要 seek 回绕 */
    char hw_err[200];   /* 没走成硬解的原因（诊断用） */
};

static void set_err(char *err, int errlen, const char *what, int code) {
    if (!err || errlen <= 0) return;
    char e[160] = {0};
    if (code < 0) av_strerror(code, e, sizeof(e));
    snprintf(err, errlen, "%s%s%s", what, code < 0 ? ": " : "", e);
}

static enum AVPixelFormat get_format_vaapi(AVCodecContext *ctx, const enum AVPixelFormat *fmts) {
    (void)ctx;
    for (const enum AVPixelFormat *p = fmts; *p != AV_PIX_FMT_NONE; p++) {
        if (*p == AV_PIX_FMT_VAAPI) return *p;
    }
    return AV_PIX_FMT_NONE;
}

WvDecoder *wv_open(const char *path, char *err, int errlen) {
    av_log_set_level(AV_LOG_ERROR);
    WvDecoder *d = calloc(1, sizeof(*d));
    if (!d) return NULL;

    int r = avformat_open_input(&d->fmt, path, NULL, NULL);
    if (r < 0) { set_err(err, errlen, "avformat_open_input", r); goto fail; }
    r = avformat_find_stream_info(d->fmt, NULL);
    if (r < 0) { set_err(err, errlen, "find_stream_info", r); goto fail; }
    d->video_stream = av_find_best_stream(d->fmt, AVMEDIA_TYPE_VIDEO, -1, -1, NULL, 0);
    if (d->video_stream < 0) { set_err(err, errlen, "没有视频流", 0); goto fail; }

    const AVCodec *dec = avcodec_find_decoder(d->fmt->streams[d->video_stream]->codecpar->codec_id);
    if (!dec) { set_err(err, errlen, "没有对应的解码器", 0); goto fail; }
    d->cc = avcodec_alloc_context3(dec);
    if (!d->cc) { set_err(err, errlen, "avcodec_alloc_context3 失败", 0); goto fail; }
    avcodec_parameters_to_context(d->cc, d->fmt->streams[d->video_stream]->codecpar);

    /* ① 进程内 VAAPI 设备（拿不到就走软件，hw 标记为 0） */
    r = av_hwdevice_ctx_create(&d->device, AV_HWDEVICE_TYPE_VAAPI, "/dev/dri/renderD128", NULL, 0);
    if (r == 0) {
        d->frames = av_hwframe_ctx_alloc(d->device);
        if (d->frames) {
            AVHWFramesContext *fc = (AVHWFramesContext *)d->frames->data;
            fc->format = AV_PIX_FMT_VAAPI;
            fc->sw_format = AV_PIX_FMT_NV12;
            fc->width = d->cc->width;
            fc->height = d->cc->height;
            if (av_hwframe_ctx_init(d->frames) >= 0) {
                /* ② 两条都要给：只给 frames 会静默退化成软件解码 */
                d->cc->hw_device_ctx = av_buffer_ref(d->device);
                d->cc->hw_frames_ctx = av_buffer_ref(d->frames);
                d->cc->get_format = get_format_vaapi;
            } else {
                snprintf(d->hw_err, sizeof(d->hw_err), "av_hwframe_ctx_init 失败（NV12 %dx%d）",
                         d->cc->width, d->cc->height);
                av_buffer_unref(&d->frames);
            }
        } else {
            snprintf(d->hw_err, sizeof(d->hw_err), "av_hwframe_ctx_alloc 失败");
        }
    } else {
        char e[128] = {0};
        av_strerror(r, e, sizeof(e));
        snprintf(d->hw_err, sizeof(d->hw_err), "av_hwdevice_ctx_create(VAAPI /dev/dri/renderD128): %s", e);
    }

    r = avcodec_open2(d->cc, dec, NULL);
    if (r < 0) { set_err(err, errlen, "avcodec_open2", r); goto fail; }

    d->pkt = av_packet_alloc();
    d->frame = av_frame_alloc();
    d->mapped = av_frame_alloc();
    if (!d->pkt || !d->frame || !d->mapped) { set_err(err, errlen, "alloc packet/frame 失败", 0); goto fail; }
    return d;

fail:
    wv_close(d);
    return NULL;
}

void wv_close(WvDecoder *d) {
    if (!d) return;
    wv_release(d);
    if (d->pkt) av_packet_free(&d->pkt);
    if (d->frame) av_frame_free(&d->frame);
    if (d->mapped) av_frame_free(&d->mapped);
    if (d->cc) avcodec_free_context(&d->cc);
    if (d->frames) av_buffer_unref(&d->frames);
    if (d->device) av_buffer_unref(&d->device);
    if (d->fmt) avformat_close_input(&d->fmt);
    free(d);
}

void wv_release(WvDecoder *d) {
    /* 这个 ffmpeg 版本没有 av_hwframe_unmap —— 解映射就是用 av_frame_unref
     * 把 mapped 帧放掉（它持着原 VA surface 的引用，放掉之后解码器才能复用那张 surface）。 */
    if (d && d->mapped && d->mapped->data[0]) av_frame_unref(d->mapped);
}

/* 把 out 填好；失败返回 <0 */
static int fill(wv_frame *out, AVFrame *mapped, AVCodecContext *cc, AVFrame *src) {
    AVDRMFrameDescriptor *desc = (AVDRMFrameDescriptor *)mapped->data[0];
    if (!desc || desc->nb_layers < 1) return -1;
    out->width = mapped->width;
    out->height = mapped->height;
    out->nb_planes = 0;
    for (int l = 0; l < desc->nb_layers && out->nb_planes < 2; l++) {
        AVDRMLayerDescriptor *L = &desc->layers[l];
        if (L->nb_planes < 1) continue;
        AVDRMPlaneDescriptor *P = &L->planes[0];
        AVDRMObjectDescriptor *O = &desc->objects[P->object_index];
        int i = out->nb_planes++;
        out->fd[i] = O->fd;
        out->fourcc[i] = L->format;
        out->offset[i] = (unsigned int)P->offset;
        out->pitch[i] = (unsigned int)P->pitch;
        out->modifier[i] = O->format_modifier;
    }
    out->colorspace = src->colorspace != AVCOL_SPC_UNSPECIFIED ? src->colorspace : cc->colorspace;
    out->color_range = src->color_range != AVCOL_RANGE_UNSPECIFIED ? src->color_range : cc->color_range;
    return out->nb_planes > 0 ? 0 : -1;
}

int wv_next(WvDecoder *d, wv_frame *out, char *err, int errlen) {
    if (!d || !out) return -1;
    wv_release(d); /* 上一帧用完才解下一帧（调用方保证画完/swap 之后才调本函数） */

    for (int guard = 0; guard < 200; guard++) {
        if (d->eof) {
            /* 壁纸要无限循环：EOF 就回到开头（和旧路 ffmpeg -stream_loop -1 等价） */
            av_seek_frame(d->fmt, d->video_stream, 0, AVSEEK_FLAG_BACKWARD);
            avcodec_flush_buffers(d->cc);
            d->eof = 0;
        }
        int r = av_read_frame(d->fmt, d->pkt);
        if (r < 0) { d->eof = 1; continue; }
        if (d->pkt->stream_index != d->video_stream) { av_packet_unref(d->pkt); continue; }

        r = avcodec_send_packet(d->cc, d->pkt);
        av_packet_unref(d->pkt);
        if (r < 0 && r != AVERROR(EAGAIN)) { set_err(err, errlen, "send_packet", r); return -1; }

        while (1) {
            r = avcodec_receive_frame(d->cc, d->frame);
            if (r == AVERROR(EAGAIN)) break;
            if (r == AVERROR_EOF) { d->eof = 1; break; }
            if (r < 0) { set_err(err, errlen, "receive_frame", r); return -1; }
            d->hw = d->frame->format == AV_PIX_FMT_VAAPI;
            /* ★ dst->format 必须先设：不设就映射成普通内存（见头文件注释） */
            d->mapped->format = AV_PIX_FMT_DRM_PRIME;
            r = av_hwframe_map(d->mapped, d->frame, AV_HWFRAME_MAP_READ);
            av_frame_unref(d->frame);
            if (r < 0) { set_err(err, errlen, "hwframe_map(DRM_PRIME)", r); return -1; }
            if (fill(out, d->mapped, d->cc, d->frame) == 0) return 1;
        }
    }
    set_err(err, errlen, "连续 200 轮没解出帧", 0);
    return -1;
}

double wv_fps(WvDecoder *d) {
    if (!d) return 0.0;
    AVRational fr = d->fmt->streams[d->video_stream]->avg_frame_rate;
    return fr.num > 0 && fr.den > 0 ? av_q2d(fr) : 0.0;
}

int wv_hw(WvDecoder *d) { return d ? d->hw : 0; }

const char *wv_hw_err(WvDecoder *d) { return d ? d->hw_err : ""; }

/* ═══════════════════ .tex 内嵌 MP4 视频贴图：内存 MP4 → RGBA ═══════════════════ */

typedef struct MemReader {
    const unsigned char *data;
    int len;
    int pos;
} MemReader;

struct WvVideoTex {
    MemReader mr;
    AVIOContext *avio;
    unsigned char *avio_buf;
    AVFormatContext *fmt;
    AVCodecContext *cc;
    AVStream *st;
    AVPacket *pkt;
    AVFrame *frame;
    AVFrame *sw_frame;  /* VAAPI 帧 transfer 回 CPU 后的 NV12 帧（软件路不用） */
    AVBufferRef *device;
    AVBufferRef *hw_frames;
    int hw;             /* 最近解出的帧是否走 VAAPI */
    int video_stream;
    double fps;
    int frames;
    double duration;
    int width, height;
};

static int mr_read(void *opaque, uint8_t *buf, int size) {
    MemReader *r = (MemReader *)opaque;
    if (r->pos >= r->len) return AVERROR_EOF;
    int n = r->len - r->pos;
    if (n > size) n = size;
    memcpy(buf, r->data + r->pos, (size_t)n);
    r->pos += n;
    return n;
}

static int64_t mr_seek(void *opaque, int64_t offset, int whence) {
    MemReader *r = (MemReader *)opaque;
    if (whence & AVSEEK_SIZE) return r->len;
    whence &= ~AVSEEK_FORCE;
    int64_t np;
    if (whence == SEEK_SET) np = offset;
    else if (whence == SEEK_CUR) np = (int64_t)r->pos + offset;
    else if (whence == SEEK_END) np = (int64_t)r->len + offset;
    else return -1;
    if (np < 0 || np > r->len) return -1;
    r->pos = (int)np;
    return np;
}

WvVideoTex *wv_vtex_open(const unsigned char *data, int len, char *err, int errlen) {
    return wv_vtex_open_mode(data, len, 1, err, errlen);
}

WvVideoTex *wv_vtex_open_mode(const unsigned char *data, int len, int allow_hw,
                              char *err, int errlen) {
    if (!data || len <= 0) { set_err(err, errlen, "空 MP4 载荷", 0); return NULL; }
    av_log_set_level(AV_LOG_ERROR);
    WvVideoTex *v = calloc(1, sizeof(*v));
    if (!v) { set_err(err, errlen, "分配解码器失败", 0); return NULL; }
    v->mr.data = data;
    v->mr.len = len;
    v->mr.pos = 0;
    v->avio_buf = av_malloc(32768);
    if (!v->avio_buf) { set_err(err, errlen, "分配 IO 缓冲失败", 0); goto fail; }
    v->avio = avio_alloc_context(v->avio_buf, 32768, 0, &v->mr, mr_read, NULL, mr_seek);
    if (!v->avio) { av_free(v->avio_buf); v->avio_buf = NULL; set_err(err, errlen, "avio_alloc_context 失败", 0); goto fail; }
    v->avio->seekable = 1;
    v->fmt = avformat_alloc_context();
    if (!v->fmt) { set_err(err, errlen, "avformat_alloc_context 失败", 0); goto fail; }
    v->fmt->pb = v->avio;
    v->fmt->flags |= AVFMT_FLAG_CUSTOM_IO;
    int r = avformat_open_input(&v->fmt, "mem.mp4", NULL, NULL);
    if (r < 0) { set_err(err, errlen, "avformat_open_input", r); goto fail; }
    r = avformat_find_stream_info(v->fmt, NULL);
    if (r < 0) { set_err(err, errlen, "avformat_find_stream_info", r); goto fail; }
    v->video_stream = av_find_best_stream(v->fmt, AVMEDIA_TYPE_VIDEO, -1, -1, NULL, 0);
    if (v->video_stream < 0) { set_err(err, errlen, "没有视频流", 0); goto fail; }
    v->st = v->fmt->streams[v->video_stream];
    const AVCodec *dec = avcodec_find_decoder(v->st->codecpar->codec_id);
    if (!dec) { set_err(err, errlen, "没有对应的解码器", 0); goto fail; }
    v->cc = avcodec_alloc_context3(dec);
    if (!v->cc) { set_err(err, errlen, "avcodec_alloc_context3 失败", 0); goto fail; }
    r = avcodec_parameters_to_context(v->cc, v->st->codecpar);
    if (r < 0) { set_err(err, errlen, "avcodec_parameters_to_context", r); goto fail; }

    /* 优先 VAAPI 硬解：与视频壁纸 0 拷贝同样的两条 ctx 设置；任一环失败就退回软件解码。 */
    if (allow_hw) {
        int hw_w = v->cc->width > 0 ? v->cc->width : v->st->codecpar->width;
        int hw_h = v->cc->height > 0 ? v->cc->height : v->st->codecpar->height;
        AVBufferRef *dev = NULL;
        int hr = av_hwdevice_ctx_create(&dev, AV_HWDEVICE_TYPE_VAAPI,
                                        "/dev/dri/renderD128", NULL, 0);
        if (hr >= 0 && hw_w > 0 && hw_h > 0) {
            AVBufferRef *fr = av_hwframe_ctx_alloc(dev);
            if (fr) {
                AVHWFramesContext *fc = (AVHWFramesContext *)fr->data;
                fc->format = AV_PIX_FMT_VAAPI;
                fc->sw_format = AV_PIX_FMT_NV12;
                fc->width = hw_w;
                fc->height = hw_h;
                if (av_hwframe_ctx_init(fr) >= 0) {
                    v->cc->hw_device_ctx = av_buffer_ref(dev);
                    v->cc->hw_frames_ctx = av_buffer_ref(fr);
                    v->cc->get_format = get_format_vaapi;
                    v->device = dev;
                    v->hw_frames = fr;
                    dev = NULL;
                    fr = NULL;
                }
                if (fr) av_buffer_unref(&fr);
            }
        }
        if (dev) av_buffer_unref(&dev);
    }

    r = avcodec_open2(v->cc, dec, NULL);
    if (r < 0) { set_err(err, errlen, "avcodec_open2", r); goto fail; }
    v->pkt = av_packet_alloc();
    v->frame = av_frame_alloc();
    v->sw_frame = av_frame_alloc();
    if (!v->pkt || !v->frame || !v->sw_frame) {
        set_err(err, errlen, "分配 packet/frame 失败", 0);
        goto fail;
    }

    AVRational fr = v->st->avg_frame_rate;
    if (fr.num <= 0 || fr.den <= 0) fr = v->st->r_frame_rate;
    if (fr.num <= 0 || fr.den <= 0) fr = (AVRational){30, 1};
    v->fps = av_q2d(fr);
    if (!(v->fps > 0.0)) v->fps = 30.0;
    v->duration = 0.0;
    if (v->st->duration != AV_NOPTS_VALUE && v->st->duration > 0)
        v->duration = v->st->duration * av_q2d(v->st->time_base);
    else if (v->fmt->duration != AV_NOPTS_VALUE && v->fmt->duration > 0)
        v->duration = (double)v->fmt->duration / AV_TIME_BASE;
    int64_t nb = v->st->nb_frames;
    if (nb <= 0 && v->duration > 0.0) nb = (int64_t)llround(v->duration * v->fps);
    if (nb <= 0) nb = 1;
    if (nb > 1000000) nb = 1000000;
    v->frames = (int)nb;
    if (v->duration <= 0.0) v->duration = v->frames / v->fps;
    v->width = v->cc->width > 0 ? v->cc->width : v->st->codecpar->width;
    v->height = v->cc->height > 0 ? v->cc->height : v->st->codecpar->height;
    if (v->width <= 0 || v->height <= 0) {
        set_err(err, errlen, "视频尺寸未知", 0);
        goto fail;
    }
    return v;

fail:
    wv_vtex_close(v);
    return NULL;
}

void wv_vtex_close(WvVideoTex *v) {
    if (!v) return;
    if (v->pkt) av_packet_free(&v->pkt);
    if (v->frame) av_frame_free(&v->frame);
    if (v->sw_frame) av_frame_free(&v->sw_frame);
    if (v->cc) avcodec_free_context(&v->cc);
    if (v->hw_frames) av_buffer_unref(&v->hw_frames);
    if (v->device) av_buffer_unref(&v->device);
    if (v->fmt) avformat_close_input(&v->fmt);
    if (v->avio) {
        av_freep(&v->avio->buffer);
        avio_context_free(&v->avio);
        v->avio_buf = NULL;
    } else if (v->avio_buf) {
        av_free(v->avio_buf);
    }
    free(v);
}

int wv_vtex_hw(WvVideoTex *v) { return v ? v->hw : 0; }

int wv_vtex_info(WvVideoTex *v, int *width, int *height, double *fps, int *frames,
                 double *duration) {
    if (!v) return -1;
    if (width) *width = v->width;
    if (height) *height = v->height;
    if (fps) *fps = v->fps;
    if (frames) *frames = v->frames;
    if (duration) *duration = v->duration;
    return 0;
}

int wv_vtex_seek(WvVideoTex *v, double time_sec, char *err, int errlen) {
    if (!v || !v->fmt || !v->st) return -1;
    if (time_sec < 0.0) time_sec = 0.0;
    int64_t ts = av_rescale_q((int64_t)llround(time_sec * AV_TIME_BASE),
                              (AVRational){1, AV_TIME_BASE}, v->st->time_base);
    int r = av_seek_frame(v->fmt, v->video_stream, ts, AVSEEK_FLAG_BACKWARD);
    if (r < 0) { set_err(err, errlen, "av_seek_frame", r); return -1; }
    avcodec_flush_buffers(v->cc);
    return 0;
}

static double vtex_frame_pts(WvVideoTex *v, AVFrame *f) {
    int64_t ts = f->best_effort_timestamp;
    if (ts == AV_NOPTS_VALUE) ts = f->pts;
    if (ts != AV_NOPTS_VALUE && v->st)
        return (double)ts * av_q2d(v->st->time_base);
    return -1.0;
}

static int clamp255(int x) { return x < 0 ? 0 : (x > 255 ? 255 : x); }

static void build_yuv_luts(int bt709, int full, int yl[256], int crr[256],
                           int cbg[256], int crg[256], int cbb[256]) {
    double kr = bt709 ? 0.2126 : 0.299;
    double kb = bt709 ? 0.0722 : 0.114;
    double kg = 1.0 - kr - kb;
    double crr_f = 2.0 * (1.0 - kr);
    double cbg_f = -2.0 * kb * (1.0 - kb) / kg;
    double crg_f = -2.0 * kr * (1.0 - kr) / kg;
    double cbb_f = 2.0 * (1.0 - kb);
    double ys = full ? 1.0 : 255.0 / 219.0;
    double yo = full ? 0.0 : -16.0 * 255.0 / 219.0;
    double cs = full ? 1.0 : 255.0 / 224.0;
    for (int i = 0; i < 256; i++) {
        yl[i] = (int)lround((i * ys + yo) * 256.0);
        double c = (i - 128.0) * cs * 256.0;
        crr[i] = (int)lround(c * crr_f);
        cbg[i] = (int)lround(c * cbg_f);
        crg[i] = (int)lround(c * crg_f);
        cbb[i] = (int)lround(c * cbb_f);
    }
}

/* 平面 YUV（420/422/444；8-bit 或 10-bit LE），cx/cy = 色度水平/垂直抽样 */
static void convert_planar(const AVFrame *f, uint8_t *out, int cx, int cy, int is16,
                           const int yl[256], const int crr[256], const int cbg[256],
                           const int crg[256], const int cbb[256]) {
    int w = f->width, h = f->height;
    for (int y = 0; y < h; y++) {
        const uint8_t *yp = f->data[0] + (size_t)y * f->linesize[0];
        const uint8_t *up = f->data[1] + (size_t)(y / cy) * f->linesize[1];
        const uint8_t *vp = f->data[2] + (size_t)(y / cy) * f->linesize[2];
        uint8_t *dst = out + (size_t)y * w * 4;
        for (int x = 0; x < w; x++) {
            int Y, U, V;
            int xi = x / cx;
            if (is16) {
                Y = (yp[2 * x] | (yp[2 * x + 1] << 8)) >> 2;
                U = (up[2 * xi] | (up[2 * xi + 1] << 8)) >> 2;
                V = (vp[2 * xi] | (vp[2 * xi + 1] << 8)) >> 2;
            } else {
                Y = yp[x];
                U = up[xi];
                V = vp[xi];
            }
            int yy = yl[Y & 255];
            dst[0] = (uint8_t)clamp255((yy + crr[V & 255]) >> 8);
            dst[1] = (uint8_t)clamp255((yy + cbg[U & 255] + crg[V & 255]) >> 8);
            dst[2] = (uint8_t)clamp255((yy + cbb[U & 255]) >> 8);
            dst[3] = 255;
            dst += 4;
        }
    }
}

static void convert_nv12(const AVFrame *f, uint8_t *out, int swap_uv,
                         const int yl[256], const int crr[256], const int cbg[256],
                         const int crg[256], const int cbb[256]) {
    int w = f->width, h = f->height;
    for (int y = 0; y < h; y++) {
        const uint8_t *yp = f->data[0] + (size_t)y * f->linesize[0];
        const uint8_t *uvp = f->data[1] + (size_t)(y / 2) * f->linesize[1];
        uint8_t *dst = out + (size_t)y * w * 4;
        for (int x = 0; x < w; x++) {
            int xi = x / 2;
            int Y = yp[x];
            int U = uvp[2 * xi + (swap_uv ? 1 : 0)];
            int V = uvp[2 * xi + (swap_uv ? 0 : 1)];
            int yy = yl[Y];
            dst[0] = (uint8_t)clamp255((yy + crr[V]) >> 8);
            dst[1] = (uint8_t)clamp255((yy + cbg[U] + crg[V]) >> 8);
            dst[2] = (uint8_t)clamp255((yy + cbb[U]) >> 8);
            dst[3] = 255;
            dst += 4;
        }
    }
}

static int convert_frame_rgba(const AVFrame *f, uint8_t *out, char *err, int errlen) {
    int w = f->width, h = f->height;
    enum AVPixelFormat fmt = (enum AVPixelFormat)f->format;
    if (fmt == AV_PIX_FMT_RGBA || fmt == AV_PIX_FMT_BGRA ||
        fmt == AV_PIX_FMT_RGB0 || fmt == AV_PIX_FMT_BGR0) {
        int swap = (fmt == AV_PIX_FMT_BGRA || fmt == AV_PIX_FMT_BGR0);
        int opaque = (fmt == AV_PIX_FMT_RGB0 || fmt == AV_PIX_FMT_BGR0);
        for (int y = 0; y < h; y++) {
            const uint8_t *sp = f->data[0] + (size_t)y * f->linesize[0];
            uint8_t *dst = out + (size_t)y * w * 4;
            for (int x = 0; x < w; x++) {
                const uint8_t *p = sp + x * 4;
                dst[0] = swap ? p[2] : p[0];
                dst[1] = p[1];
                dst[2] = swap ? p[0] : p[2];
                dst[3] = opaque ? 255 : p[3];
                dst += 4;
            }
        }
        return 0;
    }
    if (fmt == AV_PIX_FMT_RGB24 || fmt == AV_PIX_FMT_BGR24) {
        int swap = (fmt == AV_PIX_FMT_BGR24);
        for (int y = 0; y < h; y++) {
            const uint8_t *sp = f->data[0] + (size_t)y * f->linesize[0];
            uint8_t *dst = out + (size_t)y * w * 4;
            for (int x = 0; x < w; x++) {
                const uint8_t *p = sp + x * 3;
                dst[0] = swap ? p[2] : p[0];
                dst[1] = p[1];
                dst[2] = swap ? p[0] : p[2];
                dst[3] = 255;
                dst += 4;
            }
        }
        return 0;
    }
    int full = (fmt == AV_PIX_FMT_YUVJ420P || fmt == AV_PIX_FMT_YUVJ422P ||
                fmt == AV_PIX_FMT_YUVJ444P) || f->color_range == AVCOL_RANGE_JPEG;
    int bt709 = (f->colorspace == AVCOL_SPC_BT709 || f->colorspace == AVCOL_SPC_BT2020_CL ||
                 f->colorspace == AVCOL_SPC_BT2020_NCL);
    if (f->colorspace == AVCOL_SPC_UNSPECIFIED || f->colorspace == AVCOL_SPC_RESERVED)
        bt709 = h >= 720;
    int yl[256], crr[256], cbg[256], crg[256], cbb[256];
    build_yuv_luts(bt709, full, yl, crr, cbg, crg, cbb);
    switch (fmt) {
    case AV_PIX_FMT_YUV420P:
    case AV_PIX_FMT_YUVJ420P:
        convert_planar(f, out, 2, 2, 0, yl, crr, cbg, crg, cbb);
        return 0;
    case AV_PIX_FMT_YUV420P10LE:
        convert_planar(f, out, 2, 2, 1, yl, crr, cbg, crg, cbb);
        return 0;
    case AV_PIX_FMT_YUV422P:
    case AV_PIX_FMT_YUVJ422P:
        convert_planar(f, out, 2, 1, 0, yl, crr, cbg, crg, cbb);
        return 0;
    case AV_PIX_FMT_YUV422P10LE:
        convert_planar(f, out, 2, 1, 1, yl, crr, cbg, crg, cbb);
        return 0;
    case AV_PIX_FMT_YUV444P:
    case AV_PIX_FMT_YUVJ444P:
        convert_planar(f, out, 1, 1, 0, yl, crr, cbg, crg, cbb);
        return 0;
    case AV_PIX_FMT_YUV444P10LE:
        convert_planar(f, out, 1, 1, 1, yl, crr, cbg, crg, cbb);
        return 0;
    case AV_PIX_FMT_NV12:
        convert_nv12(f, out, 0, yl, crr, cbg, crg, cbb);
        return 0;
    case AV_PIX_FMT_NV21:
        convert_nv12(f, out, 1, yl, crr, cbg, crg, cbb);
        return 0;
    default: {
        const char *name = av_get_pix_fmt_name(fmt);
        set_err(err, errlen, name ? name : "未知像素格式", 0);
        return -1;
    }
    }
}

int wv_vtex_next(WvVideoTex *v, unsigned char *rgba_out, double *pts_time,
                 char *err, int errlen) {
    if (!v || !rgba_out) return -1;
    for (int guard = 0; guard < 600; guard++) {
        int r = avcodec_receive_frame(v->cc, v->frame);
        if (r == 0) {
            double pts = vtex_frame_pts(v, v->frame);
            const AVFrame *src = v->frame;
            int is_hw = (v->frame->format == AV_PIX_FMT_VAAPI);
            v->hw = is_hw;
            if (is_hw) {
                /* VAAPI → CPU（NV12），再走同一套 YUV→RGBA 转换。
                 * 对视频贴图这是"硬解 + 一次回读"，省的是 CPU 解码与反量化。 */
                av_frame_unref(v->sw_frame);
                int tr = av_hwframe_transfer_data(v->sw_frame, v->frame, 0);
                av_frame_unref(v->frame);
                if (tr < 0) {
                    set_err(err, errlen, "hwframe_transfer_data", tr);
                    return -1;
                }
                src = v->sw_frame;
                if (src->width <= 0 || src->height <= 0 || !src->data[0]) {
                    set_err(err, errlen, "硬解帧回读为空", 0);
                    av_frame_unref(v->sw_frame);
                    return -1;
                }
            }
            int cr = convert_frame_rgba(src, rgba_out, err, errlen);
            if (is_hw) {
                av_frame_unref(v->sw_frame);
            } else {
                av_frame_unref(v->frame);
            }
            if (cr < 0) return -1;
            if (pts_time) *pts_time = pts;
            return 1;
        }
        if (r != AVERROR(EAGAIN) && r != AVERROR_EOF) {
            set_err(err, errlen, "receive_frame", r);
            return -1;
        }
        if (r == AVERROR_EOF) {
            if (av_seek_frame(v->fmt, v->video_stream, 0, AVSEEK_FLAG_BACKWARD) < 0) {
                set_err(err, errlen, "回绕 seek 失败", 0);
                return -1;
            }
            avcodec_flush_buffers(v->cc);
            continue;
        }
        r = av_read_frame(v->fmt, v->pkt);
        if (r < 0) {
            if (av_seek_frame(v->fmt, v->video_stream, 0, AVSEEK_FLAG_BACKWARD) < 0) {
                set_err(err, errlen, "EOF 回绕 seek 失败", 0);
                return -1;
            }
            avcodec_flush_buffers(v->cc);
            continue;
        }
        if (v->pkt->stream_index != v->video_stream) {
            av_packet_unref(v->pkt);
            continue;
        }
        r = avcodec_send_packet(v->cc, v->pkt);
        av_packet_unref(v->pkt);
        if (r < 0 && r != AVERROR(EAGAIN)) {
            set_err(err, errlen, "send_packet", r);
            return -1;
        }
    }
    set_err(err, errlen, "连续多轮没解出帧", 0);
    return -1;
}
