// SPDX-License-Identifier: LicenseRef-MIT-NC
//!
//! **`.tex` 内嵌 MP4 视频贴图**（`Payload::Mp4`）：内存里的 MP4 由 C shim 解码成
//! RGBA 帧，后台线程按场景时刻逐帧推进，渲染线程把新帧 `glTexSubImage2D` 上传。
//!
//! 为什么单独做一条路（不复用整张视频壁纸的 0 拷贝解码）：视频壁纸输出的是整屏
//! dmabuf，而场景贴图要作为普通 2D 贴图被作者 shader（如 `genericimage4` + 色键）
//! 采样；画面还需要跟随场景时钟/暂停/循环，并且同一张 `.tex` 可能被多个图层引用。

use std::ffi::{c_char, c_void};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

extern "C" {
    fn wv_vtex_open(
        data: *const u8,
        len: i32,
        err: *mut c_char,
        errlen: i32,
    ) -> *mut c_void;
    fn wv_vtex_open_mode(
        data: *const u8,
        len: i32,
        allow_hw: i32,
        err: *mut c_char,
        errlen: i32,
    ) -> *mut c_void;
    fn wv_vtex_hw(v: *mut c_void) -> i32;
    fn wv_vtex_close(v: *mut c_void);
    fn wv_vtex_info(
        v: *mut c_void,
        width: *mut i32,
        height: *mut i32,
        fps: *mut f64,
        frames: *mut i32,
        duration: *mut f64,
    ) -> i32;
    fn wv_vtex_next(
        v: *mut c_void,
        rgba_out: *mut u8,
        pts_time: *mut f64,
        err: *mut c_char,
        errlen: i32,
    ) -> i32;
    fn wv_vtex_seek(v: *mut c_void, time_sec: f64, err: *mut c_char, errlen: i32) -> i32;
}

fn cstr(buf: &[c_char]) -> String {
    let bytes: Vec<u8> = buf
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8)
        .collect();
    let s = String::from_utf8_lossy(&bytes).into_owned();
    if s.is_empty() { "未知错误".into() } else { s }
}

/// 视频贴图是否允许优先走 VAAPI 硬解（默认允许；`WE_VTEX_HW=0` 强制软件，A/B/排障用）。
fn hw_allowed() -> bool {
    std::env::var("WE_VTEX_HW")
        .map(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "off" | "no"))
        .unwrap_or(true)
}

/// C 解码器所有权 + 它读取的内存 MP4 载荷（保持载荷存活到 C 关闭之后）。
struct RawDecoder {
    _raw: Box<[u8]>,
    c: *mut c_void,
}

// 只在单一线程里使用（open 时主线程解第一帧，随后整体移交给后台线程）
unsafe impl Send for RawDecoder {}

impl RawDecoder {
    fn open(raw: Box<[u8]>) -> Result<RawDecoder, String> {
        Self::open_mode(raw, hw_allowed())
    }

    fn open_mode(raw: Box<[u8]>, allow_hw: bool) -> Result<RawDecoder, String> {
        if raw.is_empty() || raw.len() > i32::MAX as usize {
            return Err("MP4 载荷大小异常".into());
        }
        let mut err = [0i8; 256];
        let c = unsafe {
            if allow_hw {
                wv_vtex_open(
                    raw.as_ptr(),
                    raw.len() as i32,
                    err.as_mut_ptr(),
                    err.len() as i32,
                )
            } else {
                wv_vtex_open_mode(
                    raw.as_ptr(),
                    raw.len() as i32,
                    0,
                    err.as_mut_ptr(),
                    err.len() as i32,
                )
            }
        };
        if c.is_null() {
            return Err(format!("打开 MP4 失败：{}", cstr(&err)));
        }
        Ok(RawDecoder { _raw: raw, c })
    }

    fn used_hw(&self) -> bool {
        !self.c.is_null() && unsafe { wv_vtex_hw(self.c) } != 0
    }

    /// 硬解在运行中失败（少见：个别码流/驱动）⇒ 关掉当前解码器，用同一份内存载荷
    /// 软件解码重开。不丢数据；由调用方负责把播放位置推进到目标帧。
    fn reopen_software(&mut self) -> Result<(), String> {
        let raw = self._raw.to_vec().into_boxed_slice();
        let mut err = [0i8; 256];
        let c = unsafe {
            wv_vtex_open_mode(
                raw.as_ptr(),
                raw.len() as i32,
                0,
                err.as_mut_ptr(),
                err.len() as i32,
            )
        };
        if c.is_null() {
            return Err(format!("软件解码重开失败：{}", cstr(&err)));
        }
        let old = std::mem::replace(&mut self.c, c);
        self._raw = raw;
        unsafe { wv_vtex_close(old) };
        Ok(())
    }

    fn info(&self) -> (u32, u32, f64, u32, f32) {
        let (mut w, mut h, mut fps, mut frames, mut dur) = (0i32, 0i32, 0.0f64, 0i32, 0.0f64);
        unsafe {
            wv_vtex_info(
                self.c,
                &mut w,
                &mut h,
                &mut fps,
                &mut frames,
                &mut dur,
            );
        }
        (
            w.max(0) as u32,
            h.max(0) as u32,
            if fps > 0.0 { fps } else { 30.0 },
            frames.max(1) as u32,
            dur.max(0.0) as f32,
        )
    }

    fn next(&mut self, out: &mut [u8]) -> Result<f64, String> {
        let mut pts = -1.0f64;
        let mut err = [0i8; 256];
        let r = unsafe {
            wv_vtex_next(
                self.c,
                out.as_mut_ptr(),
                &mut pts,
                err.as_mut_ptr(),
                err.len() as i32,
            )
        };
        if r == 1 {
            Ok(pts)
        } else {
            Err(format!("解码失败：{}", cstr(&err)))
        }
    }

    fn seek(&mut self, time_sec: f64) -> Result<(), String> {
        let mut err = [0i8; 256];
        let r = unsafe { wv_vtex_seek(self.c, time_sec, err.as_mut_ptr(), err.len() as i32) };
        if r == 0 {
            Ok(())
        } else {
            Err(format!("seek 失败：{}", cstr(&err)))
        }
    }
}

impl Drop for RawDecoder {
    fn drop(&mut self) {
        if !self.c.is_null() {
            unsafe { wv_vtex_close(self.c) };
            self.c = std::ptr::null_mut();
        }
    }
}

struct State {
    target: u32,
    latest_idx: u32,
    latest_rgba: Vec<u8>,
    latest_seq: u64,
    stop: bool,
    error: Option<String>,
}

struct Shared {
    state: Mutex<State>,
    cv: Condvar,
}

/// 一张内嵌 MP4 视频贴图的运行时：后台解码线程 + 最新帧共享槽。
pub struct VideoTexture {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub frames: u32,
    pub duration: f32,
    /// 首帧解码实际走的是否 VAAPI 硬解（日志/诊断用）
    pub decode_hw: bool,
    /// 上传时是否翻行（与静态贴图路径的 `make_texture*` 朝向约定一致）
    flip: bool,
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
    last_uploaded: Option<u32>,
    logged_error: bool,
}


/// 场景时刻（秒）→ 循环帧号：每帧从 `k / fps` 开始显示，浮点误差用 1e-4 抵消。
fn frame_for_time(now: f32, fps: f64, frames: u32) -> u32 {
    let t = now.max(0.0) as f64;
    let fps = if fps > 0.0 { fps } else { 30.0 };
    let f = frames.max(1) as f64;
    ((t * fps + 1e-4).floor()).rem_euclid(f) as u32
}

fn idx_from_pts(pts: f64, fps: f64, frames: u32) -> u32 {
    if !pts.is_finite() || pts < 0.0 {
        return 0;
    }
    let f = frames.max(1) as i64;
    ((pts * fps).round() as i64).rem_euclid(f) as u32
}

fn worker_loop(
    mut dec: RawDecoder,
    shared: Arc<Shared>,
    width: u32,
    height: u32,
    fps: f64,
    frames: u32,
    first_idx: u32,
) {
    let size = (width as usize) * (height as usize) * 4;
    let mut buf = vec![0u8; size];
    let mut cur_idx = first_idx;
    let frames_i = frames.max(1) as i64;
    let fps_safe = if fps > 0.0 { fps } else { 30.0 };
    let mut hw_fallback_tried = false;
    loop {
        {
            let mut st = shared.state.lock().unwrap();
            loop {
                if st.stop {
                    return;
                }
                if st.target != cur_idx {
                    break;
                }
                st = shared.cv.wait(st).unwrap();
            }
        }
        let mut did_seek = false;
        loop {
            let (target_now, stop) = {
                let st = shared.state.lock().unwrap();
                (st.target, st.stop)
            };
            if stop {
                return;
            }
            if cur_idx == target_now {
                break;
            }
            let dist = (target_now as i64 - cur_idx as i64).rem_euclid(frames_i);
            if !did_seek && dist > 12 {
                // 时间跳得远（离线 --t 等）：先 seek 到目标附近再顺解
                if dec.seek(target_now as f64 / fps_safe).is_ok() {
                    did_seek = true;
                }
            }
            match dec.next(&mut buf) {
                Ok(pts) => {
                    let idx = if pts.is_finite() && pts >= 0.0 {
                        idx_from_pts(pts, fps_safe, frames)
                    } else {
                        (cur_idx + 1) % frames.max(1)
                    };
                    cur_idx = idx;
                    {
                        let mut st = shared.state.lock().unwrap();
                        std::mem::swap(&mut st.latest_rgba, &mut buf);
                        st.latest_idx = cur_idx;
                        st.latest_seq = st.latest_seq.wrapping_add(1);
                        shared.cv.notify_all();
                    }
                }
                Err(e) => {
                    // 硬解失败且还没回退过 ⇒ 换成软件解码从当前位置继续（不让一个驱动
                    // 不支持的码流把整张视频贴图停掉）。
                    if !hw_fallback_tried && dec.used_hw() {
                        hw_fallback_tried = true;
                        let (width2, height2, fps2, frames2, _) = dec.info();
                        if width2 == width
                            && height2 == height
                            && frames2 == frames
                            && dec.reopen_software().is_ok()
                        {
                            cur_idx = 0;
                            let _ = fps2;
                            continue;
                        }
                    }
                    let mut st = shared.state.lock().unwrap();
                    st.error = Some(e);
                    shared.cv.notify_all();
                    return;
                }
            }
        }
    }
}

impl VideoTexture {
    /// 打开内存 MP4，解出首帧并返回 `(VideoTexture, 首帧 RGBA)`。
    /// `flip` = 后续逐帧上传时是否翻行（对齐静态贴图 GL 行序约定）。
    pub fn open(mp4: Vec<u8>, flip: bool) -> Result<(VideoTexture, Vec<u8>), String> {
        let mut dec = RawDecoder::open(mp4.into_boxed_slice())?;
        let (width, height, fps, frames, duration) = dec.info();
        if width == 0 || height == 0 || width > 16384 || height > 16384 {
            return Err(format!("视频尺寸异常 {width}x{height}"));
        }
        let size = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| "视频帧尺寸溢出".to_string())?;
        if size > 512 * 1024 * 1024 {
            return Err(format!("视频帧过大 {width}x{height}"));
        }
        let mut first = vec![0u8; size];
        let pts = dec.next(&mut first)?;
        let decode_hw = dec.used_hw();
        let first_idx = idx_from_pts(pts, fps, frames);
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                target: first_idx,
                latest_idx: first_idx,
                latest_rgba: vec![0u8; size],
                latest_seq: 0,
                stop: false,
                error: None,
            }),
            cv: Condvar::new(),
        });
        let sh2 = shared.clone();
        let worker = std::thread::Builder::new()
            .name(format!("vtex-{width}x{height}"))
            .spawn(move || worker_loop(dec, sh2, width, height, fps, frames, first_idx))
            .map_err(|e| format!("起视频贴图解码线程失败：{e}"))?;
        Ok((
            VideoTexture {
                width,
                height,
                fps,
                frames,
                duration,
                decode_hw,
                flip,
                shared,
                worker: Some(worker),
                last_uploaded: Some(first_idx),
                logged_error: false,
            },
            first,
        ))
    }

    /// 场景时刻对应的帧号（循环取模）。
    pub fn frame_index(&self, now: f32) -> u32 {
        frame_for_time(now, self.fps, self.frames)
    }

    /// 请求目标帧并在有新帧时上传到 GL 贴图。
    /// `wait=true`（离线固定步长渲染）时等到目标帧解出，保证 `--t` / `--frames` 可复现。
    pub fn update(
        &mut self,
        gl: &crate::gl_ctx::Gl,
        tex: glow::Texture,
        tex_w: u32,
        tex_h: u32,
        target: u32,
        wait: bool,
    ) -> Result<(), String> {
        let mut st = self.shared.state.lock().unwrap();
        if st.error.is_none() && !st.stop && st.target != target {
            st.target = target;
            self.shared.cv.notify_all();
        }
        if wait {
            let deadline = Instant::now() + Duration::from_secs(20);
            while st.error.is_none() && !st.stop && st.latest_idx != target {
                let now = Instant::now();
                if now >= deadline {
                    break;
                }
                let (g, res) = self
                    .shared
                    .cv
                    .wait_timeout(st, deadline - now)
                    .unwrap();
                st = g;
                if res.timed_out() {
                    break;
                }
            }
        }
        if let Some(e) = st.error.clone() {
            if !self.logged_error {
                self.logged_error = true;
                eprintln!("[视频贴图] 解码停止：{e}");
            }
            return Ok(());
        }
        let expect = (tex_w as usize) * (tex_h as usize) * 4;
        if st.latest_idx != self.last_uploaded.unwrap_or(u32::MAX)
            && st.latest_rgba.len() == expect
        {
            if let Some(dir) = std::env::var_os("WE_VTEX_DUMP") {
                let p = std::path::Path::new(&dir).join(format!("vtex_{}.png", st.latest_idx));
                if let Some(img) =
                    image::RgbaImage::from_raw(tex_w, tex_h, st.latest_rgba.clone())
                {
                    let _ = img.save(&p);
                    eprintln!("[视频贴图] dump → {}", p.display());
                }
            }
            let t0 = std::time::Instant::now();
            gl.replace_texture_rect(
                tex,
                tex_w,
                tex_h,
                0,
                0,
                tex_w,
                tex_h,
                &st.latest_rgba,
                self.flip,
            )?;
            self.last_uploaded = Some(st.latest_idx);
            if std::env::var_os("WE_DEBUG_VTEX").is_some() {
                eprintln!(
                    "[视频贴图] 上传帧 {}（{:.2} ms）",
                    st.latest_idx,
                    t0.elapsed().as_secs_f64() * 1000.0
                );
            }
        }
        Ok(())
    }
}

impl Drop for VideoTexture {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            if let Ok(mut st) = self.shared.state.lock() {
                st.stop = true;
                self.shared.cv.notify_all();
            }
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_for_time_rounds_to_interval_and_wraps() {
        let (fps, n) = (30.0, 243u32);
        assert_eq!(frame_for_time(0.0, fps, n), 0);
        assert_eq!(frame_for_time(1.0 / 30.0, fps, n), 1);
        assert_eq!(frame_for_time(2.0, fps, n), 60);
        assert_eq!(frame_for_time(8.1, fps, n), 0, "整段结束回到第 0 帧");
        assert_eq!(frame_for_time(8.1 + 1.0 / 30.0, fps, n), 1);
        assert_eq!(frame_for_time(-5.0, fps, n), 0, "负时间夹到 0");
        assert_eq!(frame_for_time(1.0, 0.0, n), 30, "坏 fps 回退 30");
        assert_eq!(frame_for_time(1.0, fps, 0), 0, "0 帧按 1 帧处理");
    }

    #[test]
    fn rejects_non_mp4_and_truncated_payloads() {
        assert!(RawDecoder::open(Vec::new().into_boxed_slice()).is_err());
        assert!(RawDecoder::open(b"not an mp4 at all".to_vec().into_boxed_slice()).is_err());
        // 假 ftyp 头但后面没有 moov/mdat：打开失败也必须干净释放（不崩溃/不重复释放）
        let mut bad = vec![0u8; 64];
        bad[..32].copy_from_slice(b"\0\0\0\x20ftypisom\0\0\x02\0isomiso2avc1mp41");
        assert!(RawDecoder::open(bad.into_boxed_slice()).is_err());
    }

    #[test]
    fn idx_from_pts_uses_nearest_frame() {
        assert_eq!(idx_from_pts(0.0, 30.0, 243), 0);
        assert_eq!(idx_from_pts(0.0333333, 30.0, 243), 1);
        assert_eq!(idx_from_pts(2.0, 30.0, 243), 60);
        assert_eq!(idx_from_pts(8.1, 30.0, 243), 0);
        assert_eq!(idx_from_pts(-1.0, 30.0, 243), 0);
        assert_eq!(idx_from_pts(60.0 / 30.0, 30.0, 1), 0);
    }
}
