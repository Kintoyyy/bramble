//! Follows the Windows clipboard, on a thread of its own: other programs can take their time
//! to hand over what was copied, and large pictures take a moment to convert.
//!
//! What password managers mark as private is never read. Only pinned clips are written to disk.

use bramble::clips::{Body, Picture, Pixels};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::BITMAPINFOHEADER;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, Owned, PCWSTR, Result, w};

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const WM_JOB: u32 = WM_APP + 1;
/// Programs often write the clipboard in several steps.
const SETTLE_MS: u32 = 60;
/// Of the small copies shown on the cards.
const SMALL: (u32, u32) = (420, 260);
/// Larger pictures than this are left alone.
const MAX_PIXELS: u64 = 80_000_000;

pub enum Told {
    Copied(Body),
    /// The pinned clips from the last time, the latest first.
    Kept(Vec<(PathBuf, Body)>),
    /// What was asked for is on the clipboard now.
    Placed { picture: bool },
    /// A picture in the size it is shown at.
    Large { id: u64, pixels: Pixels },
}

enum Job {
    Watch { on: bool, pictures: bool },
    Place { body: Body, wait: Duration },
    Keep { file: PathBuf, body: Body },
    Forget(PathBuf),
    Enlarge { id: u64, png: Arc<[u8]>, room: (u32, u32) },
}

pub struct Clipboard {
    jobs: Sender<Job>,
    window: isize,
    pub news: Receiver<Told>,
}

impl Clipboard {
    /// `news` is posted to `keyboard` when there is some. `folder` is where pinned clips are.
    pub fn start(keyboard: HWND, news: u32, folder: Option<PathBuf>) -> Self {
        let (jobs, inbox) = channel();
        let (tell, told) = channel();
        let (ready, window) = channel();
        let keyboard = keyboard.0 as isize;
        std::thread::spawn(move || {
            let outbox = Outbox { tell, keyboard, news };
            drop(work(&inbox, &outbox, folder.as_deref(), &ready));
        });
        Self { jobs, window: window.recv().unwrap_or(0), news: told }
    }

    fn ask(&self, job: Job) {
        let _ = self.jobs.send(job);
        let _ = unsafe { PostMessageW(Some(HWND(self.window as *mut _)), WM_JOB, WPARAM(0), LPARAM(0)) };
    }

    pub fn watch(&self, on: bool, pictures: bool) {
        self.ask(Job::Watch { on, pictures });
    }

    /// Puts something on the clipboard; `Told::Placed` follows after `wait`, which gives a
    /// remote computer time to notice.
    pub fn place(&self, body: Body, wait: Duration) {
        self.ask(Job::Place { body, wait });
    }

    pub fn keep(&self, file: PathBuf, body: Body) {
        self.ask(Job::Keep { file, body });
    }

    pub fn forget(&self, file: PathBuf) {
        self.ask(Job::Forget(file));
    }

    pub fn enlarge(&self, id: u64, png: Arc<[u8]>, room: (u32, u32)) {
        self.ask(Job::Enlarge { id, png, room });
    }
}

struct Outbox {
    tell: Sender<Told>,
    keyboard: isize,
    news: u32,
}

impl Outbox {
    fn tell(&self, told: Told) {
        let _ = self.tell.send(told);
        let _ = unsafe { PostMessageW(Some(HWND(self.keyboard as *mut _)), self.news, WPARAM(0), LPARAM(0)) };
    }
}

struct Worker {
    window: HWND,
    wic: IWICImagingFactory,
    /// Names of formats that say something should not be remembered, and of PNG.
    private: [u32; 2],
    history: u32,
    png: u32,
    watch: bool,
    pictures: bool,
    /// The state of the clipboard after writing it ourselves.
    own: u32,
}

fn work(inbox: &Receiver<Job>, outbox: &Outbox, folder: Option<&Path>, ready: &Sender<isize>) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let instance = GetModuleHandleW(None)?;
        let class = w!("BrambleClipboard");
        unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance.into(), lpszClassName: class, ..Default::default() });
        let window = CreateWindowExW(Default::default(), class, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None)?;
        let named = |name: PCWSTR| RegisterClipboardFormatW(name);
        let mut me = Worker {
            window,
            wic: CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?,
            private: [named(w!("ExcludeClipboardContentFromMonitorProcessing")), named(w!("Clipboard Viewer Ignore"))],
            history: named(w!("CanIncludeInClipboardHistory")),
            png: named(w!("PNG")),
            watch: false,
            pictures: true,
            own: 0,
        };
        let _ = ready.send(window.0 as isize);
        if let Some(folder) = folder {
            let kept = me.load(folder);
            if !kept.is_empty() {
                outbox.tell(Told::Kept(kept));
            }
        }
        AddClipboardFormatListener(window)?;
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            match msg.message {
                WM_CLIPBOARDUPDATE if me.watch => _ = SetTimer(Some(window), 1, SETTLE_MS, None),
                WM_TIMER => {
                    let _ = KillTimer(Some(window), 1);
                    if me.watch && let Some(body) = me.read() {
                        outbox.tell(Told::Copied(body));
                    }
                }
                WM_JOB => {
                    while let Ok(job) = inbox.try_recv() {
                        me.run(job, outbox);
                    }
                }
                _ => _ = DispatchMessageW(&msg),
            }
        }
    }
    Ok(())
}

/// Closes the clipboard when dropped.
struct Open;

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

impl Worker {
    fn run(&mut self, job: Job, outbox: &Outbox) {
        match job {
            Job::Watch { on, pictures } => (self.watch, self.pictures) = (on, pictures),
            Job::Place { body, wait } => {
                if self.write(&body).is_ok() {
                    std::thread::sleep(wait);
                    outbox.tell(Told::Placed { picture: body.is_picture() });
                }
            }
            Job::Keep { file, body } => {
                let _ = std::fs::create_dir_all(file.parent().unwrap());
                let _ = match &body {
                    Body::Text(t) => std::fs::write(file, t.as_bytes()),
                    Body::Picture(p) => std::fs::write(file, &p.png),
                };
            }
            Job::Forget(file) => _ = std::fs::remove_file(file),
            Job::Enlarge { id, png, room } => {
                if let Ok(pixels) = self.decode(&png).and_then(|p| self.shrink(&p, room)) {
                    outbox.tell(Told::Large { id, pixels });
                }
            }
        }
    }

    fn load(&self, folder: &Path) -> Vec<(PathBuf, Body)> {
        let files = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|f| f.path());
        let mut kept: Vec<_> = files
            .filter_map(|file| {
                let when = file.metadata().ok()?.modified().ok()?;
                let body = match file.extension()?.to_str()? {
                    "txt" => Body::Text(String::from_utf8_lossy(&std::fs::read(&file).ok()?).trim_start_matches('\u{FEFF}').into()),
                    "png" => self.picture(std::fs::read(&file).ok()?.into()).ok()?,
                    _ => return None,
                };
                Some((when, file, body))
            })
            .collect();
        kept.sort_by_key(|(when, ..)| std::cmp::Reverse(*when));
        kept.into_iter().map(|(_, file, body)| (file, body)).collect()
    }

    // ---- clipboard -------------------------------------------------------

    /// Someone else may be using it right now.
    fn open(&self) -> Result<Open> {
        for _ in 0..12 {
            if unsafe { OpenClipboard(Some(self.window)) }.is_ok() {
                return Ok(Open);
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        unsafe { OpenClipboard(Some(self.window)) }.map(|_| Open)
    }

    fn read(&self) -> Option<Body> {
        enum Raw {
            Text(String),
            Png(Vec<u8>),
            Dib(Vec<u8>),
        }
        let has = |format: u32| unsafe { IsClipboardFormatAvailable(format) }.is_ok();
        let raw = {
            if unsafe { GetClipboardSequenceNumber() } == self.own {
                return None;
            }
            let _open = self.open().ok()?;
            if self.private.iter().any(|f| has(*f)) || has(self.history) && bytes(self.history)?.first() == Some(&0) {
                return None;
            }
            if has(CF_UNICODETEXT) {
                let units: Vec<u16> = bytes(CF_UNICODETEXT)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|u| *u != 0).collect();
                Raw::Text(String::from_utf16_lossy(&units))
            } else if !self.pictures {
                return None;
            } else if has(self.png) {
                Raw::Png(bytes(self.png)?)
            } else if has(CF_DIB) {
                Raw::Dib(bytes(CF_DIB)?)
            } else {
                return None;
            }
        };
        // The clipboard is free again for others; the rest takes a while.
        match raw {
            Raw::Text(t) if t.is_empty() => None,
            Raw::Text(t) => Some(Body::Text(t.into())),
            Raw::Png(png) => self.picture(png.into()).ok(),
            Raw::Dib(dib) => {
                let picture = self.decode(&bmp_file(&dib)?).ok()?;
                self.picture(self.encode(&picture).ok()?.into()).ok()
            }
        }
    }

    fn write(&mut self, body: &Body) -> Result<()> {
        // Whatever has to be converted is converted before others have to wait.
        let formats = match body {
            Body::Text(t) => {
                // Windows programs expect their own kind of line ends.
                let text = t.replace("\r\n", "\n").replace('\n', "\r\n");
                vec![(CF_UNICODETEXT, text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect())]
            }
            Body::Picture(p) => vec![(self.png, p.png.to_vec()), (CF_DIB, self.dib(&p.png)?)],
        };
        let open = self.open()?;
        unsafe {
            EmptyClipboard()?;
            for (format, data) in &formats {
                let memory = Owned::new(GlobalAlloc(GMEM_MOVEABLE, data.len())?);
                let to = GlobalLock(*memory);
                if to.is_null() {
                    return Err(E_OUTOFMEMORY.into());
                }
                std::ptr::copy_nonoverlapping(data.as_ptr(), to.cast(), data.len());
                let _ = GlobalUnlock(*memory);
                SetClipboardData(*format, Some(HANDLE(memory.0)))?;
                std::mem::forget(memory); // it belongs to Windows now
            }
        }
        drop(open);
        self.own = unsafe { GetClipboardSequenceNumber() };
        Ok(())
    }

    // ---- pictures --------------------------------------------------------

    fn picture(&self, png: Arc<[u8]>) -> Result<Body> {
        let whole = self.decode(&png)?;
        let (mut width, mut height) = (0, 0);
        unsafe { whole.GetSize(&mut width, &mut height)? };
        if width as u64 * height as u64 > MAX_PIXELS {
            return Err(E_OUTOFMEMORY.into());
        }
        let small = Arc::new(self.shrink(&whole, SMALL)?);
        Ok(Body::Picture(Picture { png, width, height, small }))
    }

    fn decode(&self, file: &[u8]) -> Result<IWICBitmapSource> {
        unsafe {
            let stream = self.wic.CreateStream()?;
            stream.InitializeFromMemory(file)?;
            let decoder = self.wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            // Decoded right away, because `file` is only borrowed.
            self.wic.CreateBitmapFromSource(&decoder.GetFrame(0)?, WICBitmapCacheOnLoad)?.cast()
        }
    }

    fn convert(&self, from: &IWICBitmapSource, format: &windows::core::GUID) -> Result<IWICBitmapSource> {
        unsafe {
            let to = self.wic.CreateFormatConverter()?;
            to.Initialize(from, format, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            to.cast()
        }
    }

    /// A copy that fits into `room`, never larger than the picture itself.
    fn shrink(&self, from: &IWICBitmapSource, room: (u32, u32)) -> Result<Pixels> {
        unsafe {
            let (mut w, mut h) = (0, 0);
            from.GetSize(&mut w, &mut h)?;
            let by = (room.0 as f32 / w as f32).min(room.1 as f32 / h as f32).min(1.0);
            let (width, height) = (((w as f32 * by) as u32).max(1), ((h as f32 * by) as u32).max(1));
            let scaler = self.wic.CreateBitmapScaler()?;
            scaler.Initialize(&self.convert(from, &GUID_WICPixelFormat32bppPBGRA)?, width, height, WICBitmapInterpolationModeFant)?;
            let mut data = vec![0u8; (width * height * 4) as usize];
            scaler.CopyPixels(std::ptr::null(), width * 4, &mut data)?;
            Ok(Pixels { width, height, data })
        }
    }

    fn encode(&self, picture: &IWICBitmapSource) -> Result<Vec<u8>> {
        unsafe {
            let stream = CreateStreamOnHGlobal(HGLOBAL::default(), true)?;
            let encoder = self.wic.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
            encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let mut frame = None;
            encoder.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
            let frame = frame.ok_or(E_FAIL)?;
            frame.Initialize(None)?;
            frame.WriteSource(picture, std::ptr::null())?;
            frame.Commit()?;
            encoder.Commit()?;
            let mut about = STATSTG::default();
            stream.Stat(&mut about, STATFLAG_NONAME)?;
            let memory = GetHGlobalFromStream(&stream)?;
            let from = GlobalLock(memory) as *const u8;
            let png = std::slice::from_raw_parts(from, about.cbSize as usize).to_vec();
            let _ = GlobalUnlock(memory);
            Ok(png)
        }
    }

    /// The form that every Windows program understands. It cannot be see-through, so what is
    /// gets a white background.
    fn dib(&self, png: &[u8]) -> Result<Vec<u8>> {
        let picture = self.convert(&self.decode(png)?, &GUID_WICPixelFormat32bppPBGRA)?;
        let (mut w, mut h) = (0, 0);
        unsafe { picture.GetSize(&mut w, &mut h)? };
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        unsafe { picture.CopyPixels(std::ptr::null(), w * 4, &mut pixels)? };
        let header = BITMAPINFOHEADER { biSize: 40, biWidth: w as i32, biHeight: h as i32, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut out = unsafe { std::slice::from_raw_parts((&raw const header).cast::<u8>(), 40) }.to_vec();
        out.reserve(pixels.len());
        for row in pixels.chunks_exact((w * 4) as usize).rev() {
            out.extend(row.chunks_exact(4).flat_map(|p| {
                let white = 255 - p[3];
                [p[0] + white, p[1] + white, p[2] + white, 255]
            }));
        }
        Ok(out)
    }
}

/// What the open clipboard has in this format.
fn bytes(format: u32) -> Option<Vec<u8>> {
    unsafe {
        let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
        let from = GlobalLock(memory) as *const u8;
        if from.is_null() {
            return None;
        }
        let data = std::slice::from_raw_parts(from, GlobalSize(memory)).to_vec();
        let _ = GlobalUnlock(memory);
        Some(data)
    }
}

/// The clipboard has bitmaps without the header that a file starts with.
fn bmp_file(dib: &[u8]) -> Option<Vec<u8>> {
    let number = |at: usize| Some(u32::from_le_bytes(dib.get(at..at + 4)?.try_into().ok()?));
    let (size, bits, packing, colors) = (number(0)?, number(12)? >> 16, number(16)?, number(32)?);
    let masks = match (size, packing) {
        (40, 3) => 12,
        (40, 6) => 16,
        _ => 0,
    };
    let palette = if bits <= 8 && colors == 0 { 1 << bits } else { colors };
    let start = 14 + size.checked_add(masks)?.checked_add(palette.checked_mul(4)?)?;
    let mut file = Vec::with_capacity(14 + dib.len());
    file.extend(b"BM");
    file.extend((14 + dib.len() as u32).to_le_bytes());
    file.extend([0; 4]);
    file.extend(start.to_le_bytes());
    file.extend(dib);
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worker() -> Worker {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let wic = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            Worker { window: HWND::default(), wic, private: [0; 2], history: 0, png: 0, watch: false, pictures: true, own: 0 }
        }
    }

    /// 24-bit picture as the clipboard has it: rows from the bottom up, padded to 4 bytes.
    fn sample(w: usize, h: usize) -> Vec<u8> {
        let header = BITMAPINFOHEADER { biSize: 40, biWidth: w as i32, biHeight: h as i32, biPlanes: 1, biBitCount: 24, ..Default::default() };
        let mut dib = unsafe { std::slice::from_raw_parts((&raw const header).cast::<u8>(), 40) }.to_vec();
        for y in (0..h).rev() {
            let row: Vec<u8> = (0..w).flat_map(|x| [(x * 7) as u8, (y * 11) as u8, 200]).collect();
            dib.extend(&row);
            dib.resize(dib.len().next_multiple_of(4), 0);
        }
        dib
    }

    #[test]
    fn a_copied_bitmap_comes_back_the_same() {
        let me = worker();
        let picture = me.decode(&bmp_file(&sample(61, 33)).unwrap()).unwrap();
        let png = me.encode(&picture).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        let Ok(Body::Picture(p)) = me.picture(png.into()) else { panic!() };
        assert_eq!((p.width, p.height, p.small.width), (61, 33, 61));
        let dib = me.dib(&p.png).unwrap();
        let at = |x: usize, y: usize| &dib[40 + ((32 - y) * 61 + x) * 4..][..4];
        assert_eq!(at(0, 0), [0, 0, 200, 255]);
        assert_eq!(at(10, 20), [70, 220, 200, 255]);
    }

    #[test]
    fn large_pictures_get_a_small_copy() {
        let me = worker();
        let picture = me.decode(&bmp_file(&sample(1600, 2560)).unwrap()).unwrap();
        let t = std::time::Instant::now();
        let Ok(Body::Picture(p)) = me.picture(me.encode(&picture).unwrap().into()) else { panic!() };
        println!("a whole screen: {:?}, {} KB", t.elapsed(), p.png.len() / 1024);
        assert!(p.small.width <= SMALL.0 && p.small.height == SMALL.1);
        assert_eq!(p.small.data.len(), (p.small.width * p.small.height * 4) as usize);
    }

    #[test]
    fn broken_bitmaps_are_refused() {
        assert!(bmp_file(&[1, 2, 3]).is_none());
        assert!(worker().decode(&bmp_file(&[255; 64]).unwrap_or_default()).is_err());
    }
}
