//! WASAPI process loopback. A window includes one verified process tree.
//! A display excludes ours. Neither path can open endpoint loopback.
mod identity;
mod pcm;
mod window;

pub use window::Window;

use super::share::Error;
use crate::app_audio::Input;
use std::{mem::ManuallyDrop, ptr, sync::mpsc, thread, time::Duration};
use windows::{
    Win32::{
        Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
        Media::Audio::{
            AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY, AUDCLNT_BUFFERFLAGS_SILENT,
            AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            AUDCLNT_STREAMFLAGS_LOOPBACK, AUDIOCLIENT_ACTIVATION_PARAMS,
            AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, ActivateAudioInterfaceAsync,
            IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler,
            IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient, IAudioClient,
            PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
            PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVE_FORMAT_PCM, WAVEFORMATEX,
        },
        System::{
            Com::{
                BLOB, COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize,
                StructuredStorage::{
                    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
                },
            },
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
            Threading::{CreateEventW, WaitForSingleObject},
            Variant::VT_BLOB,
        },
    },
    core::{HRESULT, Interface, Owned, Ref, implement},
};

pub fn display_available() -> bool {
    windows_version::OsVersion::current().build >= 20348
}

enum Scope {
    Display,
    Window(window::Guard),
}

#[derive(Clone, Copy)]
enum Loopback {
    ExcludeSideband,
    IncludeWindow(u32),
}

impl Scope {
    fn checked(&self) -> Result<Loopback, Error> {
        match self {
            Self::Display => Ok(Loopback::ExcludeSideband),
            Self::Window(guard) => guard.pid().map(Loopback::IncludeWindow),
        }
    }
}

fn activation(scope: Loopback) -> AUDIOCLIENT_ACTIVATION_PARAMS {
    let (pid, mode) = match scope {
        Loopback::ExcludeSideband => (
            std::process::id(),
            PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
        ),
        Loopback::IncludeWindow(pid) => (pid, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE),
    };
    AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: mode,
            },
        },
    }
}

// The completion handler is agile. GetActivateResult and every interface
// operation run on the one recording thread, in the same MTA.
#[allow(
    clippy::ref_as_ptr,
    clippy::inline_always,
    reason = "Generated Windows COM vtable"
)]
mod completion {
    use super::{
        IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler,
        IActivateAudioInterfaceCompletionHandler_Impl, Ref, implement, mpsc,
    };
    #[implement(IActivateAudioInterfaceCompletionHandler)]
    pub(super) struct Completion(pub(super) mpsc::Sender<()>);

    impl IActivateAudioInterfaceCompletionHandler_Impl for Completion_Impl {
        fn ActivateCompleted(
            &self,
            _: Ref<'_, IActivateAudioInterfaceAsyncOperation>,
        ) -> windows::core::Result<()> {
            let _ = self.0.send(());
            Ok(())
        }
    }
}

fn activate(scope: Loopback) -> Result<IAudioClient, Error> {
    let mut params = activation(scope);
    // This PROPVARIANT borrows the stack blob for ActivateAudioInterfaceAsync.
    // It must never call PropVariantClear on that memory.
    let variant = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: u32::try_from(size_of_val(&params)).map_err(|_| Error::Capture)?,
                        pBlobData: ptr::from_mut(&mut params).cast(),
                    },
                },
                ..Default::default()
            }),
        },
    });
    let (tx, rx) = mpsc::channel();
    let handler: IActivateAudioInterfaceCompletionHandler = completion::Completion(tx).into();
    // SAFETY: the process-loopback path, IID and activation parameters
    // match. Windows copies the input and retains the COM handler.
    let operation = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&raw const *variant),
            &handler,
        )
    }
    .map_err(|_| Error::Unavailable)?;
    rx.recv_timeout(Duration::from_secs(3))
        .map_err(|_| Error::Capture)?;
    let mut result = HRESULT::default();
    let mut object = None;
    // SAFETY: activation completed and both output slots are live.
    unsafe { operation.GetActivateResult(&raw mut result, &raw mut object) }
        .and_then(|()| result.ok())
        .map_err(|_| Error::Capture)?;
    object
        .ok_or(Error::Capture)?
        .cast()
        .map_err(|_| Error::Capture)
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: exactly one successful CoInitializeEx on this thread.
        unsafe { CoUninitialize() };
    }
}

struct Counter(u64);
impl Counter {
    fn frequency() -> Result<Self, Error> {
        let mut hz = 0;
        // SAFETY: valid output storage.
        unsafe { QueryPerformanceFrequency(&raw mut hz) }.map_err(|_| Error::Capture)?;
        if hz <= 0 {
            return Err(Error::Capture);
        }
        Ok(Self(hz.cast_unsigned()))
    }

    fn now(&self) -> Result<u64, Error> {
        let mut count = 0;
        // SAFETY: valid output storage. Match GetBuffer's 100 ns units.
        unsafe { QueryPerformanceCounter(&raw mut count) }.map_err(|_| Error::Capture)?;
        u64::try_from(i128::from(count) * 10_000_000 / i128::from(self.0))
            .map_err(|_| Error::Capture)
    }
}

#[allow(
    clippy::cast_ptr_alignment,
    reason = "WASAPI returns bytes. Check i16 alignment before reading."
)]
fn read_packet(
    reader: &IAudioCaptureClient,
    pcm: &mut pcm::Pcm,
    counter: &Counter,
) -> Result<(), Error> {
    let (mut data, mut frames, mut flags, mut time) = (ptr::null_mut(), 0, 0, 0);
    let now = counter.now()?;
    // SAFETY: only the MTA thread reads the initialized capture client.
    // Every nonempty packet is released on this thread before the next read.
    unsafe {
        reader.GetBuffer(
            &raw mut data,
            &raw mut frames,
            &raw mut flags,
            None,
            Some(&raw mut time),
        )
    }
    .map_err(|_| Error::Capture)?;
    if frames == 0 {
        return Ok(());
    }
    let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0.cast_unsigned() != 0;
    let valid =
        frames <= 48_000 && (silent || (!data.is_null() && data.cast::<i16>().is_aligned()));
    if valid {
        let samples = (!silent).then(|| {
            // SAFETY: Initialize requested packed stereo i16. WASAPI owns
            // exactly this packet until ReleaseBuffer. Silent buffers may be null.
            unsafe { std::slice::from_raw_parts(data.cast::<i16>(), frames as usize * 2) }
        });
        let gap = flags & AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0.cast_unsigned() != 0;
        let stamped =
            flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0.cast_unsigned() == 0 && time != 0;
        pcm.packet(frames, samples, stamped.then_some(time), now, gap);
    }
    // SAFETY: the slices are out of scope and the count is unchanged.
    unsafe { reader.ReleaseBuffer(frames) }.map_err(|_| Error::Capture)?;
    if !valid {
        return Err(Error::Format);
    }
    Ok(())
}

fn run(
    scope: Loopback,
    mut pcm: pcm::Pcm,
    counter: &Counter,
    ready: &mpsc::Sender<Result<(), Error>>,
    commands: &mpsc::Receiver<()>,
) -> Result<(), Error> {
    // SAFETY: this private thread starts with no COM apartment.
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
        .ok()
        .map_err(|_| Error::Capture)?;
    let _apartment = Apartment;
    // SAFETY: unnamed auto-reset event, owned until after the client drops.
    let event =
        unsafe { Owned::new(CreateEventW(None, false, false, None).map_err(|_| Error::Capture)?) };
    let client = activate(scope)?;
    let format = WAVEFORMATEX {
        wFormatTag: u16::try_from(WAVE_FORMAT_PCM).map_err(|_| Error::Format)?,
        nChannels: 2,
        nSamplesPerSec: 48_000,
        nAvgBytesPerSec: 192_000,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    // SAFETY: the shared virtual device can convert PCM across endpoints.
    // No audio is recorded until the publisher acknowledges this track.
    let reader: IAudioCaptureClient = unsafe {
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK
                    | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
                    | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
                0,
                0,
                &raw const format,
                None,
            )
            .map_err(|_| Error::Format)?;
        client.SetEventHandle(*event).map_err(|_| Error::Capture)?;
        client.GetService().map_err(|_| Error::Capture)?
    };
    ready.send(Ok(())).map_err(|_| Error::Capture)?;
    if commands.recv().is_err() {
        return Ok(());
    }
    // SAFETY: all required services are live, and Start is called once.
    unsafe { client.Start() }.map_err(|_| Error::Capture)?;
    ready.send(Ok(())).map_err(|_| Error::Capture)?;
    while matches!(commands.try_recv(), Err(mpsc::TryRecvError::Empty)) {
        // SAFETY: the event is valid. The timeout bounds teardown on silence.
        match unsafe { WaitForSingleObject(*event, 15) } {
            WAIT_OBJECT_0 | WAIT_TIMEOUT => (),
            _ => return Err(Error::Capture),
        }
        // Bound each wake even if a producer continuously fills the queue.
        for _ in 0..8 {
            // SAFETY: the service belongs to this initialized client.
            if unsafe { reader.GetNextPacketSize() }.map_err(|_| Error::Capture)? == 0 {
                break;
            }
            read_packet(&reader, &mut pcm, counter)?;
        }
    }
    // SAFETY: teardown on the same thread before releasing the interfaces.
    unsafe { client.Stop() }.map_err(|_| Error::Capture)
}

/// The two handshakes separate initialization from starting after the
/// publication is accepted. Dropping an unstarted capture cancels it.
pub struct Capture {
    scope: Scope,
    commands: Option<mpsc::Sender<()>>,
    results: mpsc::Receiver<Result<(), Error>>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Capture {
    pub fn display(input: Input, clock: impl FnOnce() -> u32) -> Result<Self, Error> {
        Self::open(Scope::Display, input, clock)
    }

    fn open(scope: Scope, input: Input, clock: impl FnOnce() -> u32) -> Result<Self, Error> {
        if !display_available() {
            return Err(Error::Unavailable);
        }
        let mode = scope.checked()?;
        let counter = Counter::frequency()?;
        let pcm = pcm::Pcm {
            input,
            anchor: counter.now()?,
            timestamp: clock(),
            next: None,
        };
        let (commands, rx) = mpsc::channel();
        let (tx, results) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("share-wasapi".into())
            .spawn(move || {
                if let Err(e) = run(mode, pcm, &counter, &tx, &rx) {
                    let _ = tx.send(Err(e));
                }
            })
            .map_err(|_| Error::Capture)?;
        let capture = Self {
            scope,
            commands: Some(commands),
            results,
            thread: Some(thread),
        };
        capture.ready()?;
        capture.check()?;
        Ok(capture)
    }

    fn ready(&self) -> Result<(), Error> {
        self.results
            .recv_timeout(Duration::from_secs(4))
            .map_err(|_| Error::Capture)?
    }

    pub fn start(&mut self) -> Result<(), Error> {
        self.check()?;
        self.commands
            .as_ref()
            .ok_or(Error::Capture)?
            .send(())
            .map_err(|_| Error::Capture)?;
        self.ready()?;
        self.check()
    }

    pub fn check(&self) -> Result<(), Error> {
        // The publisher calls this before every drain. A lost window
        // discards the entire queue and can never switch to a display.
        self.scope.checked()?;
        match self.results.try_recv() {
            Err(mpsc::TryRecvError::Empty) => Ok(()),
            Ok(Err(e)) => Err(e),
            _ => Err(Error::Capture),
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.commands.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_app_audio_display_excludes_this_process_tree() {
        let params = activation(Loopback::ExcludeSideband);
        assert_eq!(
            params.ActivationType,
            AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK
        );
        // SAFETY: activation initialized the ProcessLoopbackParams member.
        let scope = unsafe { params.Anonymous.ProcessLoopbackParams };
        assert_eq!(scope.TargetProcessId, std::process::id());
        assert_eq!(
            scope.ProcessLoopbackMode,
            PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE
        );
    }

    #[test]
    fn windows_app_audio_window_includes_only_the_selected_process_tree() {
        let selected = 367;
        let params = activation(Loopback::IncludeWindow(selected));
        assert_eq!(
            params.ActivationType,
            AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK
        );
        // SAFETY: activation initialized the ProcessLoopbackParams member.
        let scope = unsafe { params.Anonymous.ProcessLoopbackParams };
        assert_eq!(scope.TargetProcessId, selected);
        assert_eq!(
            scope.ProcessLoopbackMode,
            PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE
        );
    }
}
