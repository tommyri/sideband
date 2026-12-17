//! Private Core Audio tap and tap-only aggregate device. The HAL owns a
//! copy of the callback block. No user data pointers outlive their buffers.
use super::Error;
use crate::app_audio::Input;
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{AnyThread, rc::Retained};
use objc2_core_audio as hal;
use objc2_core_audio_types::{
    AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp, AudioTimeStampFlags,
    kAudioFormatFlagsNativeFloatPacked, kAudioFormatLinearPCM,
};
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_foundation::{NSArray, NSNumber, NSUUID};
use std::{
    cell::RefCell,
    mem::MaybeUninit,
    ptr::{self, NonNull},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

/// SAFETY: the property must return precisely one plain value of T. Only
/// numeric ids, the C audio stream description and a retained CFString
/// pointer are read here.
unsafe fn property<T: Copy>(object: u32, selector: u32, scope: u32, pid: Option<i32>) -> Option<T> {
    let address = hal::AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: hal::kAudioObjectPropertyElementMain,
    };
    let mut data = MaybeUninit::<T>::uninit();
    let expected = u32::try_from(size_of::<T>()).ok()?;
    let mut size = expected;
    let (len, qualifier) = match pid.as_ref() {
        Some(id) => (4, ptr::from_ref(id).cast()),
        None => (0, ptr::null()),
    };
    // A stream list can be longer than one ID. HAL may return a prefix
    // when the caller supplies a short buffer.
    if selector == hal::kAudioDevicePropertyStreams {
        // SAFETY: the address and size are valid and this property has no qualifier.
        let status = unsafe {
            hal::AudioObjectGetPropertyDataSize(
                object,
                NonNull::from(&address),
                0,
                ptr::null(),
                NonNull::from(&mut size),
            )
        };
        if status != 0 || size != expected {
            return None;
        }
    }
    // SAFETY: the address, optional pid and output are valid throughout
    // the call. HAL cannot write more than the given buffer size.
    let status = unsafe {
        hal::AudioObjectGetPropertyData(
            object,
            NonNull::from(&address),
            len,
            qualifier,
            NonNull::from(&mut size),
            NonNull::from(&mut data).cast(),
        )
    };
    if status != 0 || size != expected {
        return None;
    }
    // SAFETY: the exact-sized property was initialized on success.
    Some(unsafe { data.assume_init() })
}

const GLOBAL: u32 = hal::kAudioObjectPropertyScopeGlobal;

pub(super) fn process_object(pid: i32) -> Option<u32> {
    // SAFETY: the translation takes a pid_t qualifier and returns an
    // AudioObjectID. Check the reverse mapping to reject stale processes.
    unsafe {
        let id = property::<u32>(
            hal::kAudioObjectSystemObject.cast_unsigned(),
            hal::kAudioHardwarePropertyTranslatePIDToProcessObject,
            GLOBAL,
            Some(pid),
        )?;
        (id != 0 && property::<i32>(id, hal::kAudioProcessPropertyPID, GLOBAL, None)? == pid)
            .then_some(id)
    }
}

pub(super) fn process_list() -> Result<Vec<u32>, Error> {
    let system = hal::kAudioObjectSystemObject.cast_unsigned();
    let address = hal::AudioObjectPropertyAddress {
        mSelector: hal::kAudioHardwarePropertyProcessObjectList,
        mScope: GLOBAL,
        mElement: hal::kAudioObjectPropertyElementMain,
    };
    // A process can start or exit between the size and data reads.
    // Retry once. An incomplete result cannot widen the mix.
    for _ in 0..2 {
        let mut bytes = 0;
        // SAFETY: global process list has no qualifier and returns AudioObjectIDs.
        access(unsafe {
            hal::AudioObjectGetPropertyDataSize(
                system,
                NonNull::from(&address),
                0,
                ptr::null(),
                NonNull::from(&mut bytes),
            )
        })?;
        if bytes == 0 || !bytes.is_multiple_of(4) || bytes > 4 * 8192 {
            return Err(Error::SourceLost);
        }
        let mut objects = vec![0u32; bytes as usize / 4];
        let mut written = bytes;
        // SAFETY: initialized u32 array of the exact requested byte length.
        let status = unsafe {
            hal::AudioObjectGetPropertyData(
                system,
                NonNull::from(&address),
                0,
                ptr::null(),
                NonNull::from(&mut written),
                NonNull::from(&mut objects[0]).cast(),
            )
        };
        if status == 0 && written == bytes {
            objects.sort_unstable();
            return Ok(objects);
        }
    }
    Err(Error::SourceLost)
}

pub(super) fn identity(object: u32) -> Option<(i32, String)> {
    // SAFETY: the process PID is pid_t. HAL transfers a retained CFString
    // for the process bundle ID. Reject missing IDs and stale mappings.
    unsafe {
        let pid = property::<i32>(object, hal::kAudioProcessPropertyPID, GLOBAL, None)?;
        if pid <= 0 || process_object(pid)? != object {
            return None;
        }
        let raw =
            property::<*mut CFString>(object, hal::kAudioProcessPropertyBundleID, GLOBAL, None)?;
        let name = CFRetained::from_raw(NonNull::new(raw)?);
        Some((pid, name.to_string()))
    }
}

fn description(objects: &[u32]) -> Retained<hal::CATapDescription> {
    let ids: Vec<_> = objects.iter().copied().map(NSNumber::new_u32).collect();
    let included = NSArray::from_retained_slice(&ids);
    // SAFETY: caller gated macOS 14.2. Only positively identified Core
    // Audio process objects can enter either capture scope.
    unsafe {
        let tap = hal::CATapDescription::initStereoMixdownOfProcesses(
            hal::CATapDescription::alloc(),
            &included,
        );
        tap.setExclusive(false);
        tap.setPrivate(true);
        tap.setMuteBehavior(hal::CATapMuteBehavior::Unmuted);
        if objc2::available!(macos = 26.0) {
            tap.setProcessRestoreEnabled(false);
        }
        tap
    }
}

type Properties = CFDictionary<CFString, CFType>;

fn aggregate(tap_uid: &CFString) -> CFRetained<Properties> {
    let yes = CFNumber::new_i32(1);
    let sub = Properties::from_slices(
        &[&CFString::from_str("uid"), &CFString::from_str("drift")],
        &[tap_uid, &yes],
    );
    let taps = CFArray::from_objects(&[&*sub]);
    let uid = NSUUID::UUID().UUIDString();
    // Leave tapautostart off. Starting a silent app must never block
    // session teardown waiting for its first sound.
    Properties::from_slices(
        &[
            &CFString::from_str("name"),
            &CFString::from_str("uid"),
            &CFString::from_str("private"),
            &CFString::from_str("taps"),
        ],
        &[
            &CFString::from_str("Sideband app audio"),
            &CFString::from_str(&uid.to_string()),
            &yes,
            &taps,
        ],
    )
}

fn supported(format: &AudioStreamBasicDescription) -> bool {
    format.mFormatID == kAudioFormatLinearPCM
        && format.mFormatFlags == kAudioFormatFlagsNativeFloatPacked
        && format.mSampleRate.to_bits() == 48_000_f64.to_bits()
        && format.mChannelsPerFrame == 2
        && format.mBitsPerChannel == 32
        && format.mBytesPerFrame == 8
        && format.mBytesPerPacket == 8
        && format.mFramesPerPacket == 1
}

fn validate_format(device: u32) -> Result<(), Error> {
    // SAFETY: read one input stream's AudioObjectID and its virtual ASBD.
    // A different number of streams or an unsupported format fails closed.
    let format = unsafe {
        let id = property::<u32>(
            device,
            hal::kAudioDevicePropertyStreams,
            hal::kAudioObjectPropertyScopeInput,
            None,
        )
        .ok_or(Error::Format)?;
        property::<AudioStreamBasicDescription>(
            id,
            hal::kAudioStreamPropertyVirtualFormat,
            GLOBAL,
            None,
        )
    };
    format
        .as_ref()
        .filter(|f| supported(f))
        .map(|_| ())
        .ok_or(Error::Format)
}

fn access(status: i32) -> Result<(), Error> {
    if status == 0 {
        Ok(())
    } else if status.cast_unsigned() == hal::kAudioDevicePermissionsError.cast_unsigned() {
        Err(Error::Denied)
    } else {
        Err(Error::Capture)
    }
}

/// Own each resource as soon as its create call succeeds, including on any
/// subsequent setup failure. Destruction reverses the order.
pub(super) struct Stream {
    tap: u32,
    uuid: Retained<NSUUID>,
    device: u32,
    callback: hal::AudioDeviceIOProcID,
    started: bool,
    failed: Arc<AtomicBool>,
}

impl Stream {
    pub(super) fn open(
        objects: &[u32],
        input: Input,
        clock: impl FnOnce() -> u32,
    ) -> Result<Self, Error> {
        if objects.is_empty() {
            return Err(Error::SourceLost);
        }
        let desc = description(objects);
        let mut tap = 0;
        // SAFETY: macOS 14.2+ was checked before selection. The retained
        // description and output id are valid for this synchronous call.
        access(unsafe { hal::AudioHardwareCreateProcessTap(Some(&desc), &raw mut tap) })?;
        if tap == 0 {
            return Err(Error::Capture);
        }
        let mut stream = Self {
            tap,
            // SAFETY: the description exists and the OS version was checked.
            uuid: unsafe { desc.UUID() },
            device: 0,
            callback: None,
            started: false,
            failed: Arc::default(),
        };
        // SAFETY: kAudioTapPropertyUID returns a caller-owned CFString.
        let uid = unsafe {
            let raw = property::<*mut CFString>(tap, hal::kAudioTapPropertyUID, GLOBAL, None)
                .and_then(NonNull::new)
                .ok_or(Error::Capture)?;
            CFRetained::from_raw(raw)
        };
        let properties = aggregate(&uid);
        let mut device = 0;
        // SAFETY: private aggregate dictionary contains a single sub-tap
        // and no other input devices. HAL writes the new device id on success.
        access(unsafe {
            hal::AudioHardwareCreateAggregateDevice(
                properties.as_opaque(),
                NonNull::from(&mut device),
            )
        })?;
        if device == 0 {
            return Err(Error::Capture);
        }
        stream.device = device;
        validate_format(device)?;
        let mut callback = None;
        let queue = DispatchQueue::new("com.socialspeak.desktop.app-audio", None);
        let failed = stream.failed.clone();
        let state = RefCell::new(Callback::new(input, clock)?);
        let block = RcBlock::new(
            move |_: NonNull<AudioTimeStamp>,
                  list: NonNull<AudioBufferList>,
                  time: NonNull<AudioTimeStamp>,
                  _: NonNull<AudioBufferList>,
                  _: NonNull<AudioTimeStamp>| {
                if failed.load(Ordering::Relaxed) {
                    return;
                }
                // The dedicated serial queue grants exclusive access to state.
                let ok = state.try_borrow_mut().is_ok_and(|mut callback| {
                    // SAFETY: HAL supplies the list and timestamp only for this call.
                    unsafe { callback.deliver(list.as_ref(), time.as_ref()) }
                });
                if !ok {
                    failed.store(true, Ordering::Release);
                }
            },
        );
        // SAFETY: HAL retains the serial queue and copies this block until
        // the proc is destroyed. The block owns all captured storage.
        let result = unsafe {
            hal::AudioDeviceCreateIOProcIDWithBlock(
                NonNull::from(&mut callback),
                device,
                Some(&queue),
                RcBlock::as_ptr(&block),
            )
        };
        access(result)?;
        if callback.is_none() {
            return Err(Error::Capture);
        }
        stream.callback = callback;
        Ok(stream)
    }

    pub(super) fn update(&self, objects: &[u32]) -> Result<(), Error> {
        if objects.is_empty() {
            return Err(Error::SourceLost);
        }
        let desc = description(objects);
        let address = hal::AudioObjectPropertyAddress {
            mSelector: hal::kAudioTapPropertyDescription,
            mScope: GLOBAL,
            mElement: hal::kAudioObjectPropertyElementMain,
        };
        let value = Retained::as_ptr(&desc);
        let bytes = u32::try_from(size_of_val(&value)).map_err(|_| Error::Capture)?;
        // SAFETY: the description keeps this tap's UUID and lives throughout
        // the synchronous property write. HAL takes a pointer to the object pointer.
        unsafe {
            desc.setUUID(&self.uuid);
            access(hal::AudioObjectSetPropertyData(
                self.tap,
                NonNull::from(&address),
                0,
                ptr::null(),
                bytes,
                NonNull::from(&value).cast(),
            ))
        }
    }

    pub(super) fn start(&mut self) -> Result<(), Error> {
        if self.started {
            return Err(Error::Capture);
        }
        // SAFETY: the proc was registered for this live aggregate in open.
        access(unsafe { hal::AudioDeviceStart(self.device, self.callback) })?;
        self.started = true;
        Ok(())
    }

    pub(super) fn check(&self) -> Result<(), Error> {
        if self.failed.load(Ordering::Acquire) {
            Err(Error::Format)
        } else {
            Ok(())
        }
    }

    pub(super) fn check_format(&self) -> Result<(), Error> {
        validate_format(self.device)
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.failed.store(true, Ordering::Release);
        // SAFETY: ids are recorded only after creation and uniquely owned.
        // Stop callbacks before destroying their device, then release the tap.
        unsafe {
            if self.started {
                hal::AudioDeviceStop(self.device, self.callback);
            }
            if self.callback.is_some() {
                hal::AudioDeviceDestroyIOProcID(self.device, self.callback);
            }
            if self.device != 0 {
                hal::AudioHardwareDestroyAggregateDevice(self.device);
            }
            hal::AudioHardwareDestroyProcessTap(self.tap);
        }
    }
}

struct Callback {
    input: Input,
    anchor: u64,
    frequency: u64,
    position: u32,
    next: Option<u32>,
}

impl Callback {
    fn new(input: Input, clock: impl FnOnce() -> u32) -> Result<Self, Error> {
        // SAFETY: these value-only HAL timebase calls require no pointers.
        let (frequency, anchor) = unsafe {
            (
                hal::AudioConvertNanosToHostTime(1_000_000_000),
                hal::AudioGetCurrentHostTime(),
            )
        };
        if frequency == 0 {
            return Err(Error::Unavailable);
        }
        Ok(Self {
            input,
            anchor,
            frequency,
            position: clock(),
            next: None,
        })
    }

    // SAFETY: the list and its data must be HAL-owned for this call. No
    // allocations, timestamps from system calls or synchronous worker requests.
    unsafe fn deliver(&mut self, list: &AudioBufferList, time: &AudioTimeStamp) -> bool {
        if list.mNumberBuffers != 1 || !time.mFlags.contains(AudioTimeStampFlags::HostTimeValid) {
            return false;
        }
        let buffer = &list.mBuffers[0];
        if buffer.mDataByteSize == 0 {
            return true;
        }
        let len = buffer.mDataByteSize;
        if buffer.mNumberChannels != 2
            || !len.is_multiple_of(8)
            || len > 8192 * 8
            || buffer.mData.is_null()
            || !buffer.mData.cast::<f32>().is_aligned()
        {
            return false;
        }
        // SAFETY: the device virtual format was checked at start. This single
        // interleaved f32 buffer is aligned and bounded by HAL's byte count.
        let samples =
            unsafe { std::slice::from_raw_parts(buffer.mData.cast::<f32>(), len as usize / 4) };
        let delta = i128::from(time.mHostTime) - i128::from(self.anchor);
        let ticks = (delta * 48_000 / i128::from(self.frequency)).rem_euclid(1_i128 << 32);
        let measured = self
            .position
            .wrapping_add(u32::try_from(ticks).unwrap_or_default());
        // Smooth sub-millisecond rounding noise. For larger jumps let the
        // framer discard any partial frame and realign to the video clock.
        let first = self
            .next
            .filter(|next| measured.wrapping_sub(*next).cast_signed().unsigned_abs() < 48)
            .unwrap_or(measured);
        self.next = Some(first.wrapping_add(len / 8));
        let _ = self.input.push(first, samples);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_audio_types::AudioBuffer;

    #[test]
    fn private_tap_includes_one_process_without_muting_or_restoring_it() {
        if !objc2::available!(macos = 14.2) {
            return;
        }
        // Only build the description. Never ask HAL to start or create a tap.
        let tap = description(&[79]);
        // SAFETY: the description is live and the selectors are version gated.
        unsafe {
            let processes = tap.processes();
            assert_eq!(processes.len(), 1);
            assert_eq!(processes.objectAtIndex(0).unsignedIntValue(), 79);
            assert!(tap.isPrivate() && tap.isMixdown());
            assert!(!tap.isExclusive() && !tap.isMono());
            assert_eq!(tap.isMuted(), hal::CATapMuteBehavior::Unmuted);
            if objc2::available!(macos = 26.0) {
                assert!(!tap.isProcessRestoreEnabled());
            }
        }
    }

    #[test]
    fn private_device_has_only_the_requested_tap_and_no_output_device() {
        let uid = CFString::from_str("test-tap");
        let props = aggregate(&uid);
        let key = CFString::from_str;
        assert_eq!(props.len(), 4);
        let private = props.get(&key("private")).unwrap();
        assert_eq!(
            private.downcast_ref::<CFNumber>().unwrap().as_i32(),
            Some(1)
        );
        assert!(props.get(&key("subdevices")).is_none());
        assert!(props.get(&key("tapautostart")).is_none());
        let list = props.get(&key("taps")).unwrap();
        let taps = list.downcast_ref::<CFArray>().unwrap();
        assert_eq!(taps.len(), 1);
        // SAFETY: aggregate builds an array of string-keyed CF dictionaries.
        unsafe {
            let dict = taps.cast_unchecked::<CFType>().get(0).unwrap();
            let entry = dict
                .downcast_ref::<CFDictionary>()
                .unwrap()
                .cast_unchecked::<CFString, CFType>();
            assert_eq!(
                entry.get(&key("uid")).unwrap().downcast_ref::<CFString>(),
                Some(&*uid)
            );
        }
    }

    #[test]
    fn only_packed_stereo_at_the_video_clock_rate_is_supported() {
        let format = AudioStreamBasicDescription {
            mSampleRate: 48_000.0,
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagsNativeFloatPacked,
            mBytesPerPacket: 8,
            mFramesPerPacket: 1,
            mBytesPerFrame: 8,
            mChannelsPerFrame: 2,
            mBitsPerChannel: 32,
            mReserved: 0,
        };
        assert!(supported(&format));
        assert!(!supported(&AudioStreamBasicDescription {
            mSampleRate: 44100.0,
            ..format
        }));
        assert!(!supported(&AudioStreamBasicDescription {
            mFormatFlags: 0,
            ..format
        }));
        assert!(!supported(&AudioStreamBasicDescription {
            mChannelsPerFrame: 1,
            ..format
        }));
    }

    fn timestamp(ticks: u64) -> AudioTimeStamp {
        // SAFETY: all fields are numeric, including the embedded SMPTE time.
        let mut time: AudioTimeStamp = unsafe { std::mem::zeroed() };
        time.mFlags = AudioTimeStampFlags::HostTimeValid;
        time.mHostTime = ticks;
        time
    }

    #[test]
    fn callback_keeps_stereo_and_host_time_through_wrap_without_allocating() {
        let (input, mut frames) = crate::app_audio::channel();
        let mut callback = Callback {
            input,
            anchor: 1_000_000,
            frequency: 24_000_000,
            position: 0,
            next: None,
        };
        let mut pcm: [f32; 960] =
            std::array::from_fn(|i| if i.is_multiple_of(2) { 0.2 } else { -0.4 });
        let list = AudioBufferList {
            mNumberBuffers: 1,
            mBuffers: [AudioBuffer {
                mNumberChannels: 2,
                mDataByteSize: 3840,
                mData: pcm.as_mut_ptr().cast(),
            }],
        };
        // The first 10 ms precede the clock anchor. The next block has
        // one tick of rounding noise. Together they should form one frame.
        let allocations = allocation_counter::measure(|| {
            // SAFETY: list borrows the full initialized, aligned PCM array.
            unsafe {
                assert!(callback.deliver(&list, &timestamp(760_000)));
                assert!(callback.deliver(&list, &timestamp(1_000_500)));
            }
        });
        assert_eq!(allocations.count_total, 0);
        let frame = frames.ready(480).next().unwrap();
        assert_eq!(frame.timestamp, 0_u32.wrapping_sub(480));
        assert_eq!(frame.pcm[..960], pcm);
        assert_eq!(frame.pcm[960..], pcm);
    }

    #[test]
    fn callback_rejects_missing_clocks_or_unexpected_layouts_before_reading() {
        let (input, mut frames) = crate::app_audio::channel();
        let mut callback = Callback {
            input,
            anchor: 0,
            frequency: 24_000_000,
            position: 0,
            next: None,
        };
        let mut list = AudioBufferList {
            mNumberBuffers: 1,
            mBuffers: [AudioBuffer {
                mNumberChannels: 2,
                mDataByteSize: 0,
                mData: ptr::null_mut(),
            }],
        };
        let time = timestamp(0);
        // SAFETY: null buffers are permitted and must be handled without a read.
        unsafe {
            assert!(callback.deliver(&list, &time));
            assert!(!callback.deliver(
                &list,
                &AudioTimeStamp {
                    mFlags: AudioTimeStampFlags(0),
                    ..time
                }
            ));
            list.mBuffers[0].mDataByteSize = 7680;
            assert!(!callback.deliver(&list, &time));
            list.mNumberBuffers = 0;
            assert!(!callback.deliver(&list, &time));
        }
        assert!(frames.ready(960).next().is_none());
    }
}
