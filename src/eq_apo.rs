// Built as Redline's in-process Windows audio effect, separate from the editor.
mod eq_dsp;
mod eq_parametric;
mod eq_shared;

use eq_dsp::{Curve, MicGain, Playback, Processor, MAX_CHANNELS};
use eq_shared::{Effect, SharedCurve, SharedParametric, CAPTURE_CLSID_VALUE, CLSID_VALUE};
use std::{
    cell::UnsafeCell,
    ffi::c_void,
    mem::size_of,
    ptr::{copy, null_mut},
    sync::atomic::{AtomicU32, Ordering},
};

type Raw = *mut c_void;
type Hr = i32;
const OK: Hr = 0;
const E_POINTER: Hr = 0x80004003u32 as i32;
const E_INVALIDARG: Hr = 0x80070057u32 as i32;
const E_NOINTERFACE: Hr = 0x80004002u32 as i32;
const E_OUTOFMEMORY: Hr = 0x8007000eu32 as i32;
const CLASS_NOT_AVAILABLE: Hr = 0x80040111u32 as i32;
const NO_AGGREGATION: Hr = 0x80040110u32 as i32;
const FORMAT_UNSUPPORTED: Hr = 0x887d0003u32 as i32;
const INVALID_CHANNELS: Hr = 0x887d0007u32 as i32;
const ALREADY_LOCKED: Hr = 0x887d000au32 as i32;
const BUFFER_VALID: u32 = 1;
const BUFFER_SILENT: u32 = 2;
const APO_FLAGS: u32 = 15; // In-place, matching channels, rate, and sample size.

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Guid(u32, u16, u16, [u8; 8]);

const fn guid(value: u128) -> Guid {
    Guid(
        (value >> 96) as u32,
        (value >> 80) as u16,
        (value >> 64) as u16,
        (value as u64).to_be_bytes(),
    )
}

const CLSID: Guid = guid(CLSID_VALUE);
const CAPTURE_CLSID: Guid = guid(CAPTURE_CLSID_VALUE);
const UNKNOWN: Guid = guid(0x00000000_0000_0000_c000_000000000046);
const FACTORY: Guid = guid(0x00000001_0000_0000_c000_000000000046);
const PROCESSOR: Guid = guid(0xfd7f2b29_24d0_4b5c_b177_592c39f9ca10);
const CONFIGURATION: Guid = guid(0x0e5ed805_aba6_49c3_8f9a_2b8c889c4fa8);
const REAL_TIME: Guid = guid(0x9e1d6a6d_ddbc_4e95_a4c7_ad64ba37846c);
const SYSTEM_EFFECTS: Guid = guid(0x5fa00f27_add6_499a_8a9d_6b98521fa75b);
const FLOAT32: Guid = guid(0x00000003_0000_0010_8000_00aa00389b71);
static MODULE_REFS: AtomicU32 = AtomicU32::new(0);

#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemAlloc(bytes: usize) -> Raw;
}

#[repr(C)]
struct Unknown {
    query: unsafe extern "system" fn(Raw, *const Guid, *mut Raw) -> Hr,
    add: unsafe extern "system" fn(Raw) -> u32,
    release: unsafe extern "system" fn(Raw) -> u32,
}

#[repr(C)]
struct ClassFactory {
    unknown: Unknown,
    create: unsafe extern "system" fn(Raw, Raw, *const Guid, *mut Raw) -> Hr,
    lock: unsafe extern "system" fn(Raw, i32) -> Hr,
}

static FACTORY_TABLE: ClassFactory = ClassFactory {
    unknown: Unknown {
        query: factory_query,
        add: factory_add,
        release: factory_release,
    },
    create: factory_create,
    lock: factory_lock,
};
#[repr(C)]
struct FactoryInstance {
    table: &'static ClassFactory,
    effect: Effect,
}

static EQ_FACTORY: FactoryInstance = FactoryInstance {
    table: &FACTORY_TABLE,
    effect: Effect::Playback,
};
static CAPTURE_FACTORY: FactoryInstance = FactoryInstance {
    table: &FACTORY_TABLE,
    effect: Effect::Capture,
};

unsafe extern "system" fn factory_query(this: Raw, iid: *const Guid, out: *mut Raw) -> Hr {
    if iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    *out = null_mut();
    if !matches!(*iid, UNKNOWN | FACTORY) {
        return E_NOINTERFACE;
    }
    *out = this;
    factory_add(this);
    OK
}

unsafe extern "system" fn factory_add(_: Raw) -> u32 {
    MODULE_REFS.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn factory_release(_: Raw) -> u32 {
    MODULE_REFS.fetch_sub(1, Ordering::Release) - 1
}

unsafe extern "system" fn factory_lock(this: Raw, lock: i32) -> Hr {
    if lock != 0 {
        factory_add(this);
    } else {
        factory_release(this);
    }
    OK
}

unsafe extern "system" fn factory_create(
    this: Raw,
    outer: Raw,
    iid: *const Guid,
    out: *mut Raw,
) -> Hr {
    if iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    *out = null_mut();
    if !outer.is_null() {
        return NO_AGGREGATION;
    }
    let effect = (*this.cast::<FactoryInstance>()).effect;
    let mut object = Box::new(Object {
        primary: Interface {
            table: (&ENGINE_TABLE as *const Engine).cast(),
            owner: null_mut(),
        },
        configuration: Interface {
            table: (&CONFIG_TABLE as *const Configure).cast(),
            owner: null_mut(),
        },
        realtime: Interface {
            table: (&RT_TABLE as *const Realtime).cast(),
            owner: null_mut(),
        },
        references: AtomicU32::new(1),
        input_channels: AtomicU32::new(if matches!(effect, Effect::Capture) { 1 } else { 2 }),
        effect,
        runtime: UnsafeCell::new(None),
    });
    let owner = &mut *object as *mut Object;
    object.primary.owner = owner;
    object.configuration.owner = owner;
    object.realtime.owner = owner;
    MODULE_REFS.fetch_add(1, Ordering::Relaxed);
    let raw = std::ptr::addr_of_mut!((*Box::into_raw(object)).primary).cast();
    let result = query(raw, iid, out);
    release(raw);
    result
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    class: *const Guid,
    iid: *const Guid,
    out: *mut Raw,
) -> Hr {
    if class.is_null() || iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    *out = null_mut();
    let factory = match *class {
        CLSID => &EQ_FACTORY,
        CAPTURE_CLSID => &CAPTURE_FACTORY,
        _ => return CLASS_NOT_AVAILABLE,
    };
    factory_query(std::ptr::from_ref(factory).cast_mut().cast(), iid, out)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> Hr {
    i32::from(MODULE_REFS.load(Ordering::Acquire) != 0)
}

#[repr(C)]
struct Interface {
    table: *const c_void,
    owner: *mut Object,
}

struct Object {
    primary: Interface,
    configuration: Interface,
    realtime: Interface,
    references: AtomicU32,
    input_channels: AtomicU32,
    effect: Effect,
    // Windows serializes the format/lock lifecycle against the real-time call.
    runtime: UnsafeCell<Option<Box<Runtime>>>,
}

struct Runtime {
    processor: Processing,
    shared: Option<SharedCurve>,
    channels: usize,
    max_frames: u32,
}

enum Processing {
    Playback(Box<PlaybackState>),
    Capture(MicGain),
}

struct PlaybackState {
    processor: Processor,
    mapping: Option<SharedParametric>,
    profile: Playback,
    version: u64,
}

impl Processing {
    fn reset(&mut self) {
        match self {
            Self::Playback(playback) => playback.processor.reset(),
            Self::Capture(gain) => gain.reset(),
        }
    }

    fn apply(&mut self, samples: &mut [f32], channels: usize, shared: Option<&SharedCurve>) {
        match self {
            Self::Playback(playback) => {
                if let (Some(mapping), Some(curve)) = (&playback.mapping, shared) {
                    if let Some((bits, filters)) = mapping.read_change(curve, &mut playback.version) {
                        playback.profile = filters.map(Playback::Parametric)
                            .unwrap_or_else(|| Playback::Graphic(Curve::unpack(bits)));
                    }
                }
                // A previous change may still be crossfading. Retry the newest
                // complete snapshot until the processor can accept it.
                playback.processor.set_curve(playback.profile);
                playback.processor.process(samples);
            }
            Self::Capture(gain) => gain.process(samples, channels, shared.map(SharedCurve::read)),
        }
    }
}

unsafe fn object(this: Raw) -> *mut Object {
    (*this.cast::<Interface>()).owner
}

unsafe extern "system" fn query(this: Raw, iid: *const Guid, out: *mut Raw) -> Hr {
    if iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    let obj = object(this);
    *out = match *iid {
        UNKNOWN | PROCESSOR | SYSTEM_EFFECTS => std::ptr::addr_of_mut!((*obj).primary).cast(),
        CONFIGURATION => std::ptr::addr_of_mut!((*obj).configuration).cast(),
        REAL_TIME => std::ptr::addr_of_mut!((*obj).realtime).cast(),
        _ => null_mut(),
    };
    if (*out).is_null() {
        return E_NOINTERFACE;
    }
    add(this);
    OK
}

unsafe extern "system" fn add(this: Raw) -> u32 {
    (*object(this)).references.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release(this: Raw) -> u32 {
    let obj = object(this);
    let remaining = (*obj).references.fetch_sub(1, Ordering::AcqRel) - 1;
    if remaining == 0 {
        drop(Box::from_raw(obj));
        MODULE_REFS.fetch_sub(1, Ordering::Release);
    }
    remaining
}

#[repr(C)]
struct Registration {
    clsid: Guid,
    flags: u32,
    name: [u16; 256],
    copyright: [u16; 256],
    major: u32,
    minor: u32,
    min_inputs: u32,
    max_inputs: u32,
    min_outputs: u32,
    max_outputs: u32,
    max_instances: u32,
    interface_count: u32,
    interfaces: [Guid; 1],
}

#[repr(C)]
struct Engine {
    unknown: Unknown,
    reset: unsafe extern "system" fn(Raw) -> Hr,
    latency: unsafe extern "system" fn(Raw, *mut i64) -> Hr,
    registration: unsafe extern "system" fn(Raw, *mut *mut Registration) -> Hr,
    initialize: unsafe extern "system" fn(Raw, u32, *const u8) -> Hr,
    input_format: unsafe extern "system" fn(Raw, Raw, Raw, *mut Raw) -> Hr,
    output_format: unsafe extern "system" fn(Raw, Raw, Raw, *mut Raw) -> Hr,
    channels: unsafe extern "system" fn(Raw, *mut u32) -> Hr,
}

static ENGINE_TABLE: Engine = Engine {
    unknown: Unknown {
        query,
        add,
        release,
    },
    reset,
    latency,
    registration,
    initialize,
    input_format: format,
    output_format: format,
    channels,
};

unsafe extern "system" fn reset(this: Raw) -> Hr {
    if let Some(runtime) = (&mut *(*object(this)).runtime.get()).as_mut() {
        runtime.processor.reset();
    }
    OK
}

unsafe extern "system" fn latency(_: Raw, value: *mut i64) -> Hr {
    if value.is_null() {
        return E_POINTER;
    }
    *value = 0;
    OK
}

unsafe extern "system" fn registration(this: Raw, out: *mut *mut Registration) -> Hr {
    if out.is_null() {
        return E_POINTER;
    }
    let slot = CoTaskMemAlloc(size_of::<Registration>()).cast::<Registration>();
    *out = slot;
    if slot.is_null() {
        return E_OUTOFMEMORY;
    }
    let effect = (*object(this)).effect;
    let mut props = Registration {
        clsid: match effect {
            Effect::Playback => CLSID,
            Effect::Capture => CAPTURE_CLSID,
        },
        flags: APO_FLAGS,
        name: [0; 256],
        copyright: [0; 256],
        major: 1,
        minor: 0,
        min_inputs: 1,
        max_inputs: 1,
        min_outputs: 1,
        max_outputs: 1,
        max_instances: u32::MAX,
        interface_count: 1,
        interfaces: [PROCESSOR],
    };
    for (slot, ch) in props.name.iter_mut().zip(effect.name().encode_utf16()) {
        *slot = ch
    }
    slot.write(props);
    OK
}

unsafe extern "system" fn initialize(_: Raw, _: u32, _: *const u8) -> Hr {
    OK
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
struct SampleFormat {
    subtype: Guid,
    channels: u32,
    container_bytes: u32,
    bits: u32,
    rate: f32,
    mask: u32,
}

#[repr(C)]
struct MediaType {
    unknown: Unknown,
    is_compressed: usize,
    is_equal: usize,
    wave_format: usize,
    uncompressed: unsafe extern "system" fn(Raw, *mut SampleFormat) -> Hr,
}

unsafe fn media_table(media: Raw) -> &'static MediaType {
    &**media.cast::<*const MediaType>()
}

unsafe fn sample_format(media: Raw) -> Option<SampleFormat> {
    if media.is_null() {
        return None;
    }
    let mut format = SampleFormat::default();
    ((media_table(media).uncompressed)(media, &mut format) >= 0
        && format.subtype == FLOAT32
        && format.container_bytes == 4
        && format.bits == 32
        && (1..=MAX_CHANNELS as u32).contains(&format.channels)
        && (8_000.0..=384_000.0).contains(&format.rate))
    .then_some(format)
}

unsafe extern "system" fn format(this: Raw, opposite: Raw, requested: Raw, out: *mut Raw) -> Hr {
    if out.is_null() {
        return E_POINTER;
    }
    *out = null_mut();
    let Some(request) = sample_format(requested) else {
        return FORMAT_UNSUPPORTED;
    };
    if !opposite.is_null() && sample_format(opposite) != Some(request) {
        return FORMAT_UNSUPPORTED;
    }
    (*object(this))
        .input_channels
        .store(request.channels, Ordering::Relaxed);
    (media_table(requested).unknown.add)(requested);
    *out = requested;
    OK
}

unsafe extern "system" fn channels(this: Raw, out: *mut u32) -> Hr {
    if out.is_null() {
        return E_POINTER;
    }
    *out = (*object(this)).input_channels.load(Ordering::Relaxed);
    OK
}

#[repr(C)]
struct Connection {
    kind: u32,
    buffer: usize,
    max_frames: u32,
    format: Raw,
    signature: u32,
}

#[repr(C)]
struct Configure {
    unknown: Unknown,
    lock: unsafe extern "system" fn(
        Raw,
        u32,
        *const *const Connection,
        u32,
        *const *const Connection,
    ) -> Hr,
    unlock: unsafe extern "system" fn(Raw) -> Hr,
}

static CONFIG_TABLE: Configure = Configure {
    unknown: Unknown {
        query,
        add,
        release,
    },
    lock,
    unlock,
};

unsafe extern "system" fn lock(
    this: Raw,
    inputs: u32,
    input: *const *const Connection,
    outputs: u32,
    output: *const *const Connection,
) -> Hr {
    if inputs != 1 || outputs != 1 {
        return INVALID_CHANNELS;
    }
    if input.is_null() || output.is_null() || (*input).is_null() || (*output).is_null() {
        return E_POINTER;
    }
    let (input, output) = (&**input, &**output);
    let Some(format) = sample_format(input.format) else {
        return FORMAT_UNSUPPORTED;
    };
    if sample_format(output.format) != Some(format) || output.max_frames < input.max_frames {
        return E_INVALIDARG;
    }
    let state = &mut *(*object(this)).runtime.get();
    if state.is_some() {
        return ALREADY_LOCKED;
    }
    let effect = (*object(this)).effect;
    let shared = SharedCurve::reader(effect).ok();
    let channels = format.channels as usize;
    let processor = match effect {
        Effect::Playback => {
            let mapping = SharedParametric::reader().ok();
            let mut version = 1;
            let (bits, filters) = mapping.as_ref().zip(shared.as_ref())
                .and_then(|(map, curve)| map.read_change(curve, &mut version))
                .unwrap_or_default();
            let profile = filters.map(Playback::Parametric)
                .unwrap_or_else(|| Playback::Graphic(Curve::unpack(bits)));
            let Some(processor) =
                Processor::new(f64::from(format.rate), channels, profile)
            else {
                return FORMAT_UNSUPPORTED;
            };
            Processing::Playback(Box::new(PlaybackState { processor, mapping, profile, version }))
        }
        Effect::Capture => Processing::Capture(MicGain::new(format.rate, shared.as_ref().map_or(0, SharedCurve::read))),
    };
    *state = Some(Box::new(Runtime {
        processor,
        shared,
        channels,
        max_frames: input.max_frames,
    }));
    (*object(this))
        .input_channels
        .store(format.channels, Ordering::Relaxed);
    OK
}

unsafe extern "system" fn unlock(this: Raw) -> Hr {
    *(*object(this)).runtime.get() = None;
    OK
}

#[repr(C)]
struct Buffer {
    pointer: *mut f32,
    frames: u32,
    flags: u32,
    signature: u32,
}

#[repr(C)]
struct Realtime {
    unknown: Unknown,
    process: unsafe extern "system" fn(Raw, u32, *const *const Buffer, u32, *const *mut Buffer),
    input_frames: extern "system" fn(Raw, u32) -> u32,
    output_frames: extern "system" fn(Raw, u32) -> u32,
}

static RT_TABLE: Realtime = Realtime {
    unknown: Unknown {
        query,
        add,
        release,
    },
    process,
    input_frames: frames,
    output_frames: frames,
};

extern "system" fn frames(_: Raw, frames: u32) -> u32 {
    frames
}

unsafe extern "system" fn process(
    this: Raw,
    inputs: u32,
    input: *const *const Buffer,
    outputs: u32,
    output: *const *mut Buffer,
) {
    if outputs != 1 || output.is_null() || (*output).is_null() {
        return;
    }
    let target = *output;
    if inputs != 1 || input.is_null() || (*input).is_null() {
        (*target).flags = 0;
        (*target).frames = 0;
        return;
    }
    let source = *input;
    let (pointer, count, flag) = ((*source).pointer, (*source).frames, (*source).flags);
    let Some(runtime) = (&mut *(*object(this)).runtime.get()).as_mut() else {
        return;
    };
    if count > runtime.max_frames || !matches!(flag, BUFFER_VALID | BUFFER_SILENT) {
        (*target).flags = 0;
        (*target).frames = 0;
        return;
    }
    (*target).frames = count;
    (*target).flags = flag;
    if flag == BUFFER_SILENT {
        runtime.processor.reset();
        return;
    }
    let output = (*target).pointer;
    if count == 0 {
        return;
    }
    if pointer.is_null() || output.is_null() {
        (*target).flags = 0;
        (*target).frames = 0;
        return;
    }
    let count = count as usize * runtime.channels;
    if pointer != output {
        copy(pointer, output, count)
    }
    runtime.processor.apply(
        std::slice::from_raw_parts_mut(output, count),
        runtime.channels,
        runtime.shared.as_ref(),
    );
}
