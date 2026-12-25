// C ABI over the DeckLink SDK (vendor/decklink) for src/lib.rs of laterna-io-decklink. Compiled by build.rs with
// DeckLinkAPIDispatch.cpp, which loads the Desktop Video driver at run time (macOS: DeckLinkAPI.framework,
// Linux: libDeckLinkAPI.so); without a driver every call reports that instead of failing to start.
//
// Output = scheduled playback of 8-bit frames from a small pool: the one the card shows and the ones that wait for it. Each waiting
// one is a frame of delay. cn_dl_output_wait blocks until the card is done with one, so the card's clock paces the render loop.

#include "DeckLinkAPI.h"
#include "DeckLinkAPIConfiguration.h"

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

// ---- platform strings ---------------------------------------------------------------------------------

#ifdef __APPLE__
typedef CFStringRef DLString;
static std::string to_std(DLString s) {
    if (!s) return "";
    char buf[512];
    std::string out = CFStringGetCString(s, buf, sizeof buf, kCFStringEncodingUTF8) ? buf : "";
    CFRelease(s);
    return out;
}
#else
typedef const char *DLString;
static std::string to_std(DLString s) {
    if (!s) return "";
    std::string out = s;
    free((void *)s);
    return out;
}
#endif

static bool same_iid(REFIID a, REFIID b) { return memcmp(&a, &b, sizeof(REFIID)) == 0; }

#ifdef __APPLE__
static REFIID iid_unknown() { return CFUUIDGetUUIDBytes(IUnknownUUID); }
#else
static REFIID iid_unknown() { return IID_IUnknown; }
#endif

static void set_err(char *err, int len, const std::string &msg) {
    if (err && len > 0) snprintf(err, (size_t)len, "%s", msg.c_str());
}

static std::string fourcc(uint32_t v) {
    char s[5] = {(char)(v >> 24), (char)(v >> 16), (char)(v >> 8), (char)v, 0};
    return s;
}

static std::string lower(std::string s) {
    for (auto &c : s) c = (char)tolower((unsigned char)c);
    return s;
}

static bool supports(IDeckLinkOutput *o, BMDDisplayMode mode, BMDPixelFormat fmt) {
    bool ok = false;
    BMDDisplayMode actual = bmdModeUnknown;
    if (o->DoesSupportVideoMode(bmdVideoConnectionUnspecified, mode, fmt, bmdNoVideoOutputConversion,
                                bmdSupportedVideoModeDefault, &actual, &ok) != S_OK)
        return false;
    return ok;
}

static std::string device_name(IDeckLink *d) {
    std::string name;
    IDeckLinkProfileAttributes *attr = nullptr;
    if (d->QueryInterface(IID_IDeckLinkProfileAttributes, (void **)&attr) == S_OK) {
        DLString s = nullptr;
        if (attr->GetString(BMDDeckLinkDisplayName, &s) == S_OK) name = to_std(s);
        attr->Release();
    }
    return name;
}

static bool attr_flag(IDeckLink *d, BMDDeckLinkAttributeID id) {
    bool v = false;
    IDeckLinkProfileAttributes *attr = nullptr;
    if (d->QueryInterface(IID_IDeckLinkProfileAttributes, (void **)&attr) == S_OK) {
        if (attr->GetFlag(id, &v) != S_OK) v = false;
        attr->Release();
    }
    return v;
}

// ---- the devices there are --------------------------------------------------------------------------------
//
// Opened once and kept. Every IDeckLink holds threads and ports of its own in the driver; Setup asks for the devices every two seconds,
// and opening and closing them all that often beside an output that plays is the likely cause of the crash of 2026-12-21
// (libdispatch: a port that it watched was gone, while cn_dl_list ran). The driver says when a device comes or goes; only then they
// are looked for again.

/// Names a device as long as it is plugged in.
static std::string device_handle(IDeckLink *d) {
    std::string handle;
    IDeckLinkProfileAttributes *attr = nullptr;
    if (d->QueryInterface(IID_IDeckLinkProfileAttributes, (void **)&attr) == S_OK) {
        DLString s = nullptr;
        if (attr->GetString(BMDDeckLinkDeviceHandle, &s) == S_OK) handle = to_std(s);
        attr->Release();
    }
    return handle;
}

/// Hears from the driver which devices come and go. Lives as long as the process.
struct DeviceWatch : IDeckLinkDeviceNotificationCallback {
    /// something came or went since the devices were looked for
    std::atomic<bool> stale{true};

    void set_known(std::vector<std::string> handles) {
        std::lock_guard<std::mutex> g(lock);
        known = std::move(handles);
    }

    // (when it is installed the driver reports every device there is: those are known. Later one that comes is always looked
    // at anew, also one with a known handle: it was plugged out and in again, and the one kept is dead)
    HRESULT DeckLinkDeviceArrived(IDeckLink *d) override {
        bool is_starting = std::chrono::steady_clock::now() < installed + std::chrono::seconds(2);
        std::string handle = is_starting ? device_handle(d) : "";
        std::lock_guard<std::mutex> g(lock);
        bool is_known = false;
        for (const std::string &k : known) is_known = is_known || (is_starting && k == handle);
        if (!is_known) stale = true;
        return S_OK;
    }

    void install_now() {
        std::lock_guard<std::mutex> g(lock);
        installed = std::chrono::steady_clock::now();
    }

    /// An output did not open: perhaps a device kept is dead (it went and came while nobody asked). The devices are looked for
    /// again, not more often than every 10 s: looking beside a card that plays is what is avoided.
    void open_failed() {
        auto now = std::chrono::steady_clock::now();
        std::lock_guard<std::mutex> g(lock);
        if (now < looked_after_failure + std::chrono::seconds(10)) return;
        looked_after_failure = now;
        stale = true;
    }
    HRESULT DeckLinkDeviceRemoved(IDeckLink *) override {
        stale = true;
        return S_OK;
    }
    HRESULT QueryInterface(REFIID iid, LPVOID *ppv) override {
        if (same_iid(iid, iid_unknown()) || same_iid(iid, IID_IDeckLinkDeviceNotificationCallback)) {
            *ppv = this;
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }
    ULONG AddRef() override { return 2; }
    ULONG Release() override { return 1; }

private:
    std::mutex lock;
    std::vector<std::string> known;
    std::chrono::steady_clock::time_point installed{};
    std::chrono::steady_clock::time_point looked_after_failure{};
};

struct Devices {
    /// one looks for the devices at a time
    std::mutex lock;
    DeviceWatch watch;
    IDeckLinkDiscovery *discovery = nullptr;
    std::vector<IDeckLink *> found;
    /// cn_dl_list's lines of them: hundreds of questions to the driver
    std::string listed;
};

/// (never destroyed: the driver's threads may still call the watch while the process ends)
static Devices &all_devices() {
    static Devices *all = new Devices();
    return *all;
}

/// Looks for the devices when some came or went. The lock is held.
static void look_for_devices(Devices &all) {
    if (!all.watch.stale.exchange(false)) return;
    all.listed.clear();
    // (those from before are not released: closing devices is what is avoided here, and they rarely change)
    all.found.clear();
    IDeckLinkIterator *it = CreateDeckLinkIteratorInstance();
    if (!it) {
        all.watch.stale = true; // no driver yet
        return;
    }
    IDeckLink *d = nullptr;
    std::vector<std::string> handles;
    while (it->Next(&d) == S_OK && d) {
        all.found.push_back(d);
        handles.push_back(device_handle(d));
    }
    it->Release();
    all.watch.set_known(handles);
    if (!all.discovery) {
        all.discovery = CreateDeckLinkDiscoveryInstance();
        all.watch.install_now();
        if (all.discovery && all.discovery->InstallDeviceNotifications(&all.watch) != S_OK) {
            all.discovery->Release();
            all.discovery = nullptr;
        }
    }
    // (without it nobody says when a device comes: look every time until there is one, then keep those)
    if (!all.discovery && all.found.empty()) all.watch.stale = true;
}

/// The devices in iterator order (each AddRef'd; caller releases).
static std::vector<IDeckLink *> devices() {
    Devices &all = all_devices();
    std::lock_guard<std::mutex> g(all.lock);
    look_for_devices(all);
    for (IDeckLink *d : all.found) d->AddRef();
    return all.found;
}

extern "C" {

void cn_dl_free(void *p) { free(p); }

/// The driver's API version ("16.6"), or empty when no Desktop Video driver is installed.
char *cn_dl_driver_version(void) {
    std::string v;
    if (IDeckLinkAPIInformation *info = CreateDeckLinkAPIInformationInstance()) {
        DLString s = nullptr;
        if (info->GetString(BMDDeckLinkAPIVersion, &s) == S_OK) v = to_std(s);
        info->Release();
    }
    return strdup(v.c_str());
}

/// The devices with their output modes as tab-separated lines (malloc'd; free with cn_dl_free):
///   device  index  display name  has an output  external keying  internal keying
///   mode  name  four-character code  width  height  frame duration  time scale  pixels: "bgra", "yuv" (no keying) or "none"
/// A device's modes follow it; flags are 0 or 1.
char *cn_dl_list(void) {
    Devices &all = all_devices();
    std::lock_guard<std::mutex> g(all.lock);
    look_for_devices(all);
    if (!all.listed.empty()) return strdup(all.listed.c_str());
    std::string out;
    const std::vector<IDeckLink *> &devs = all.found;
    for (size_t i = 0; i < devs.size(); i++) {
        IDeckLink *d = devs[i];
        IDeckLinkOutput *o = nullptr;
        bool can_out = d->QueryInterface(IID_IDeckLinkOutput, (void **)&o) == S_OK;
        out += "device\t" + std::to_string(i) + "\t" + device_name(d) + "\t" + (can_out ? "1" : "0") + "\t" +
               (attr_flag(d, BMDDeckLinkSupportsExternalKeying) ? "1" : "0") + "\t" +
               (attr_flag(d, BMDDeckLinkSupportsInternalKeying) ? "1" : "0") + "\n";
        if (can_out) {
            IDeckLinkDisplayModeIterator *mi = nullptr;
            if (o->GetDisplayModeIterator(&mi) == S_OK && mi) {
                IDeckLinkDisplayMode *m = nullptr;
                while (mi->Next(&m) == S_OK && m) {
                    DLString s = nullptr;
                    std::string name = m->GetName(&s) == S_OK ? to_std(s) : "?";
                    BMDTimeValue dur = 0;
                    BMDTimeScale scale = 0;
                    m->GetFrameRate(&dur, &scale);
                    bool bgra = supports(o, m->GetDisplayMode(), bmdFormat8BitBGRA);
                    bool yuv = !bgra && supports(o, m->GetDisplayMode(), bmdFormat8BitYUV);
                    out += "mode\t" + name + "\t" + fourcc(m->GetDisplayMode()) + "\t" + std::to_string(m->GetWidth()) + "\t" +
                           std::to_string(m->GetHeight()) + "\t" + std::to_string(dur) + "\t" + std::to_string(scale) + "\t" +
                           (bgra ? "bgra" : yuv ? "yuv" : "none") + "\n";
                    m->Release();
                }
                mi->Release();
            }
            o->Release();
        }
    }
    all.listed = out;
    return strdup(out.c_str());
}

} // extern "C"

// ---- output -------------------------------------------------------------------------------------------------

struct DLOutput;

class Completion : public IDeckLinkVideoOutputCallback {
public:
    explicit Completion(DLOutput *o) : owner(o) {}
    HRESULT ScheduledFrameCompleted(IDeckLinkVideoFrame *frame, BMDOutputFrameCompletionResult result) override;
    HRESULT ScheduledPlaybackHasStopped() override;
    HRESULT QueryInterface(REFIID iid, LPVOID *ppv) override {
        if (same_iid(iid, iid_unknown()) || same_iid(iid, IID_IDeckLinkVideoOutputCallback)) {
            *ppv = this;
            AddRef();
            return S_OK;
        }
        *ppv = nullptr;
        return E_NOINTERFACE;
    }
    ULONG AddRef() override { return ++refs; }
    ULONG Release() override { return --refs; } // owned by DLOutput
private:
    DLOutput *owner;
    std::atomic<ULONG> refs{1};
};

struct DLOutput {
    IDeckLink *device = nullptr;
    IDeckLinkOutput *output = nullptr;
    IDeckLinkKeyer *keyer = nullptr;
    Completion *callback = nullptr;
    long width = 0, height = 0;
    BMDTimeValue duration = 0;
    BMDTimeScale scale = 0;
    int frames = 3; // in the pool; playback starts once all are filled
    BMDPixelFormat format = bmdFormat8BitBGRA; // or bmdFormat8BitYUV (2vuy) where the mode has no BGRA
    // playback group (SDK "SynchronizedPlayback"): every member enables output with the group flag; only the
    // leader starts playback, which starts all members on the same frame
    int64_t group = 0;
    bool leader = true;
    bool rec601 = false;                       // SD modes
    int64_t scheduled = 0;
    bool started = false;
    bool enabled = false;                      // EnableVideoOutput went through: the output is ours to disable
    HRESULT result = S_OK;                     // of the call that failed

    std::mutex lock;
    std::condition_variable cv;
    std::vector<IDeckLinkMutableVideoFrame *> all, free_frames;
    uint64_t completed = 0, late = 0, dropped = 0;
    bool stopped = false;
};

/// One row of BGRA (premultiplied, full range) to 8-bit 4:2:2 YUV "2vuy" (Cb Y0 Cr Y1), limited range, Rec. 709
/// (Rec. 601 for SD). key: the alpha as luma, no chroma. Fixed-point coefficients x 2^16.
static void bgra_row_to_2vuy(const uint8_t *s, uint8_t *d, long width, bool key, bool rec601) {
    // Y = 16 + 219/255 (kr R + kg G + kb B); Cb, Cr = 128 + 224/255 (...)
    const int32_t yr = rec601 ? 16829 : 11966, yg = rec601 ? 33039 : 40254, yb = rec601 ? 6416 : 4064;
    const int32_t ur = rec601 ? -9714 : -6596, ug = rec601 ? -19070 : -22189, ub = 28784;
    const int32_t vr = 28784, vg = rec601 ? -24103 : -26145, vb = rec601 ? -4681 : -2639;
    for (long x = 0; x + 1 < width; x += 2) {
        const uint8_t *p0 = s + x * 4, *p1 = p0 + 4;
        if (key) {
            d[x * 2] = 128;
            d[x * 2 + 1] = (uint8_t)(16 + (p0[3] * 219 + 127) / 255);
            d[x * 2 + 2] = 128;
            d[x * 2 + 3] = (uint8_t)(16 + (p1[3] * 219 + 127) / 255);
            continue;
        }
        int32_t b0 = p0[0], g0 = p0[1], r0 = p0[2], b1 = p1[0], g1 = p1[1], r1 = p1[2];
        int32_t y0 = 16 + ((yr * r0 + yg * g0 + yb * b0 + 32768) >> 16);
        int32_t y1 = 16 + ((yr * r1 + yg * g1 + yb * b1 + 32768) >> 16);
        int32_t r = (r0 + r1) / 2, g = (g0 + g1) / 2, b = (b0 + b1) / 2;
        int32_t u = 128 + ((ur * r + ug * g + ub * b + 32768) >> 16);
        int32_t v = 128 + ((vr * r + vg * g + vb * b + 32768) >> 16);
        d[x * 2] = (uint8_t)u;
        d[x * 2 + 1] = (uint8_t)y0;
        d[x * 2 + 2] = (uint8_t)v;
        d[x * 2 + 3] = (uint8_t)y1;
    }
}

HRESULT Completion::ScheduledFrameCompleted(IDeckLinkVideoFrame *frame, BMDOutputFrameCompletionResult result) {
    std::lock_guard<std::mutex> g(owner->lock);
    owner->completed++;
    if (result == bmdOutputFrameDisplayedLate) owner->late++;
    if (result == bmdOutputFrameDropped) owner->dropped++;
    for (IDeckLinkMutableVideoFrame *f : owner->all) {
        if ((IDeckLinkVideoFrame *)f == frame) owner->free_frames.push_back(f);
    }
    owner->cv.notify_all();
    return S_OK;
}

HRESULT Completion::ScheduledPlaybackHasStopped() {
    std::lock_guard<std::mutex> g(owner->lock);
    owner->stopped = true;
    owner->cv.notify_all();
    return S_OK;
}

static void close_output(DLOutput *o) {
    if (o->output && o->enabled) {
        if (o->started || o->group) {
            BMDTimeValue actual = 0;
            o->output->StopScheduledPlayback(0, &actual, 0);
            std::unique_lock<std::mutex> g(o->lock);
            o->cv.wait_for(g, std::chrono::seconds(1), [o] { return o->stopped; });
        }
        o->output->SetScheduledFrameCompletionCallback(nullptr);
        o->output->DisableVideoOutput();
    }
    if (o->keyer) {
        o->keyer->Disable();
        o->keyer->Release();
    }
    for (IDeckLinkMutableVideoFrame *f : o->all) f->Release();
    if (o->output) o->output->Release();
    if (o->device) o->device->Release();
    delete o->callback;
    delete o;
}

extern "C" {

/// What cn_dl_output_open says besides the output (laterna-io-decklink's ffi.rs has the same struct).
struct CnDlOpened {
    long width, height;
    /// the mode's frame duration over its time scale
    int64_t duration, scale;
    /// it starts together with its group
    int grouped;
    /// it did not open: the card did not give the output, another application may have it
    int in_use;
};

/// Opens device `selector` (index, or a part of its display name) for scheduled playback in `mode` (DeckLink mode
/// name like "1080p50", or its four-character code like "Hp50"). keying: 0 off, 1 external (fill + key on two
/// connectors), 2 internal. group > 0: synchronized start with the other outputs of that group (the first one
/// opened is the leader), if the device supports it (`grouped`). Returns NULL and an error message on failure.
void *cn_dl_output_open(const char *selector, const char *mode, int keying, int psf, int frames, int group, int leader,
                        char *err, int errlen, CnDlOpened *opened) {
    *opened = {};
    char *ver = cn_dl_driver_version();
    bool driver = ver[0] != 0;
    free(ver);
    if (!driver) {
        set_err(err, errlen, "no DeckLink driver: install Blackmagic Desktop Video");
        return nullptr;
    }
    DLOutput *o = new DLOutput();
    o->frames = frames >= 2 ? frames : 3;
    std::vector<IDeckLink *> devs = devices();
    std::string sel = selector ? selector : "0";
    char *end = nullptr;
    long index = strtol(sel.c_str(), &end, 10);
    bool by_index = !sel.empty() && end && *end == 0;
    for (size_t i = 0; i < devs.size(); i++) {
        if (!o->device && (by_index ? (long)i == index : lower(device_name(devs[i])).find(lower(sel)) != std::string::npos)) {
            o->device = devs[i];
        } else {
            devs[i]->Release();
        }
    }
    if (!o->device) {
        set_err(err, errlen, "no DeckLink device \"" + sel + "\" (" + std::to_string(devs.size()) + " found; see laterna devices decklink)");
        all_devices().watch.open_failed();
        close_output(o);
        return nullptr;
    }
    std::string dev_name = device_name(o->device);
    if (o->device->QueryInterface(IID_IDeckLinkOutput, (void **)&o->output) != S_OK) {
        o->output = nullptr;
        set_err(err, errlen, dev_name + ": no video output (check the device profile in Desktop Video Setup)");
        all_devices().watch.open_failed();
        close_output(o);
        return nullptr;
    }

    // display mode by name or four-character code
    IDeckLinkDisplayMode *found = nullptr;
    std::string want = lower(mode && *mode ? mode : "1080p50"), names;
    IDeckLinkDisplayModeIterator *mi = nullptr;
    if (o->output->GetDisplayModeIterator(&mi) == S_OK) {
        IDeckLinkDisplayMode *m = nullptr;
        while (mi->Next(&m) == S_OK) {
            DLString s = nullptr;
            std::string name = m->GetName(&s) == S_OK ? to_std(s) : "";
            if (!found && (lower(name) == want || lower(fourcc(m->GetDisplayMode())) == want)) {
                found = m;
            } else {
                names += (names.empty() ? "" : ", ") + name;
                m->Release();
            }
        }
        mi->Release();
    }
    if (!found) {
        set_err(err, errlen, dev_name + ": no output mode \"" + want + "\" (" + names + ")");
        all_devices().watch.open_failed();
        close_output(o);
        return nullptr;
    }
    BMDDisplayMode dm = found->GetDisplayMode();
    o->width = found->GetWidth();
    o->height = found->GetHeight();
    found->GetFrameRate(&o->duration, &o->scale);
    found->Release();

    o->rec601 = o->height < 720;
    // Without a keyer the frames go out as 8-bit YUV when the mode has it: the player packs them on the GPU
    // (half the bytes of BGRA, no conversion in the driver). The keyers need BGRA.
    if (!keying && supports(o->output, dm, bmdFormat8BitYUV)) {
        o->format = bmdFormat8BitYUV;
    } else if (!supports(o->output, dm, bmdFormat8BitBGRA)) {
        if (keying) {
            set_err(err, errlen, dev_name + ": in " + want + " the card takes only YUV, and keying needs BGRA. Use an " +
                                     "interlaced or lower mode (e.g. 1080i50), or fill + key on two outputs (:fill and :key)");
            all_devices().watch.open_failed();
            close_output(o);
            return nullptr;
        }
        if (!supports(o->output, dm, bmdFormat8BitYUV)) {
            set_err(err, errlen, dev_name + ": mode " + want + " is not supported for output (see laterna devices decklink)");
            all_devices().watch.open_failed();
            close_output(o);
            return nullptr;
        }
        o->format = bmdFormat8BitYUV;
    }
    if (keying) {
        bool ok = attr_flag(o->device, keying == 1 ? BMDDeckLinkSupportsExternalKeying : BMDDeckLinkSupportsInternalKeying);
        if (!ok || o->device->QueryInterface(IID_IDeckLinkKeyer, (void **)&o->keyer) != S_OK) {
            o->keyer = nullptr;
            set_err(err, errlen, dev_name + std::string(": no ") + (keying == 1 ? "external" : "internal") +
                                     " keying (the device profile may need to be changed in Desktop Video Setup)");
            all_devices().watch.open_failed();
            close_output(o);
            return nullptr;
        }
    }
    // 1080p as true progressive, or as PsF (each frame as two segments, looks like 1080i on the wire). The card
    // keeps this setting (Desktop Video Setup "1080p HD and 2K"), so set it explicitly every time.
    {
        IDeckLinkConfiguration *cfg = nullptr;
        if (o->device->QueryInterface(IID_IDeckLinkConfiguration, (void **)&cfg) == S_OK && cfg) {
            cfg->SetFlag(bmdDeckLinkConfigOutput1080pAsPsF, psf != 0);
            cfg->Release();
        }
    }
    BMDVideoOutputFlags out_flags = bmdVideoOutputFlagDefault;
    if (group > 0 && !keying && attr_flag(o->device, BMDDeckLinkSupportsSynchronizeToPlaybackGroup)) {
        IDeckLinkConfiguration *cfg = nullptr;
        if (o->device->QueryInterface(IID_IDeckLinkConfiguration, (void **)&cfg) == S_OK && cfg) {
            if (cfg->SetInt(bmdDeckLinkConfigPlaybackGroup, group) == S_OK) {
                out_flags = (BMDVideoOutputFlags)(out_flags | bmdVideoOutputSynchronizeToPlaybackGroup);
                o->group = group;
                o->leader = leader != 0;
                opened->grouped = 1;
            }
            cfg->Release();
        }
    }
    if (o->output->EnableVideoOutput(dm, out_flags) != S_OK) {
        set_err(err, errlen, dev_name + ": could not enable video output (in use by another application?)");
        opened->in_use = 1;
        all_devices().watch.open_failed();
        close_output(o);
        return nullptr;
    }
    o->enabled = true;
    if (o->keyer) {
        o->keyer->Enable(keying == 1);
        o->keyer->SetLevel(255);
    }
    int32_t row_bytes = 0;
    if (o->output->RowBytesForPixelFormat(o->format, (int32_t)o->width, &row_bytes) != S_OK || row_bytes <= 0) {
        row_bytes = (int32_t)o->width * (o->format == bmdFormat8BitBGRA ? 4 : 2);
    }
    for (int i = 0; i < o->frames; i++) {
        IDeckLinkMutableVideoFrame *f = nullptr;
        if (o->output->CreateVideoFrame((int32_t)o->width, (int32_t)o->height, row_bytes, o->format,
                                        bmdFrameFlagDefault, &f) != S_OK) {
            set_err(err, errlen, dev_name + ": could not allocate video frames");
            all_devices().watch.open_failed();
            close_output(o);
            return nullptr;
        }
        o->all.push_back(f);
        o->free_frames.push_back(f);
    }
    o->callback = new Completion(o);
    o->output->SetScheduledFrameCompletionCallback(o->callback);
    opened->width = o->width;
    opened->height = o->height;
    opened->duration = o->duration;
    opened->scale = o->scale;
    return o;
}

} // extern "C"

/// Right after a change of mode a card may refuse its first calls for a moment: until it plays, they are tried again for
/// up to a second.
template <typename F> static bool accepted(DLOutput *o, F call) {
    for (int tries = 0;; tries++) {
        o->result = call();
        if (o->result == S_OK) return true;
        if (o->started || tries >= 20) return false;
        std::this_thread::sleep_for(std::chrono::milliseconds(50));
    }
}

/// Fills a free frame with `fill(bytes, row_bytes)` and schedules it (see cn_dl_output_frame).
template <typename F> static int schedule_frame(DLOutput *o, F fill) {
    IDeckLinkMutableVideoFrame *f = nullptr;
    {
        std::unique_lock<std::mutex> g(o->lock);
        // (the caller that presents to this card waits as long: after a second the output counts as failed)
        o->cv.wait_for(g, std::chrono::seconds(1), [o] { return !o->free_frames.empty(); });
        if (o->free_frames.empty()) return 1; // the card stopped taking frames
        f = o->free_frames.back();
        o->free_frames.pop_back();
    }
    IDeckLinkVideoBuffer *buf = nullptr;
    if (f->QueryInterface(IID_IDeckLinkVideoBuffer, (void **)&buf) != S_OK) return 2;
    void *bytes = nullptr;
    buf->StartAccess(bmdBufferAccessWrite);
    buf->GetBytes(&bytes);
    if (!bytes) {
        buf->EndAccess(bmdBufferAccessWrite);
        buf->Release();
        std::lock_guard<std::mutex> g(o->lock);
        o->free_frames.push_back(f);
        return 2;
    }
    fill((uint8_t *)bytes, (long)f->GetRowBytes());
    buf->EndAccess(bmdBufferAccessWrite);
    buf->Release();
    if (!accepted(o, [&] { return o->output->ScheduleVideoFrame(f, o->scheduled * o->duration, o->duration, o->scale); })) {
        std::lock_guard<std::mutex> g(o->lock);
        o->free_frames.push_back(f);
        return 3;
    }
    o->scheduled++;
    // The leader starts the group with its last frame: the members, which come after it in each round, have one less then.
    // Members never start themselves.
    if (!o->started && o->leader && o->scheduled >= o->frames) {
        if (!accepted(o, [&] { return o->output->StartScheduledPlayback(0, o->scale, 1.0); })) return 4;
        o->started = true;
    }
    return 0;
}

extern "C" {

/// Schedules one frame. `src` is BGRA rows `stride` bytes apart; bottom_up = GL row order. key_only writes the
/// alpha as grey (fill+key on two separate outputs). Blocks until the card has room. Returns 0 on success.
int cn_dl_output_frame(void *handle, const uint8_t *src, long stride, int bottom_up, int key_only) {
    DLOutput *o = (DLOutput *)handle;
    return schedule_frame(o, [&](uint8_t *bytes, long dst_stride) {
        for (long y = 0; y < o->height; y++) {
            const uint8_t *s = src + (bottom_up ? (o->height - 1 - y) : y) * stride;
            uint8_t *d = bytes + y * dst_stride;
            if (o->format == bmdFormat8BitYUV) {
                bgra_row_to_2vuy(s, d, o->width, key_only != 0, o->rec601);
            } else if (!key_only) {
                memcpy(d, s, (size_t)o->width * 4);
            } else {
                for (long x = 0; x < o->width; x++) {
                    uint8_t a = s[x * 4 + 3];
                    d[x * 4] = a;
                    d[x * 4 + 1] = a;
                    d[x * 4 + 2] = a;
                    d[x * 4 + 3] = 255;
                }
            }
        }
    });
}

/// Schedules a frame already in the output's pixel format (cn_dl_output_format), rows top first, `stride` bytes
/// apart: a copy per row. Blocks until the card has room. Returns 0 on success.
int cn_dl_output_packed(void *handle, const uint8_t *src, long stride) {
    DLOutput *o = (DLOutput *)handle;
    return schedule_frame(o, [&](uint8_t *bytes, long dst_stride) {
        size_t row = (size_t)(stride < dst_stride ? stride : dst_stride);
        for (long y = 0; y < o->height; y++) memcpy(bytes + y * dst_stride, src + y * stride, row);
    });
}

/// Waits until the output has room for a frame, 200 ms at most.
void cn_dl_output_wait(void *handle) {
    DLOutput *o = (DLOutput *)handle;
    std::unique_lock<std::mutex> g(o->lock);
    o->cv.wait_for(g, std::chrono::milliseconds(200), [o] { return !o->free_frames.empty(); });
}

/// The pixel format frames go out in: 0 BGRA, 1 8-bit YUV 4:2:2 ("2vuy"). *rec601: SD colours.
int cn_dl_output_format(void *handle, int *rec601) {
    DLOutput *o = (DLOutput *)handle;
    *rec601 = o->rec601 ? 1 : 0;
    return o->format == bmdFormat8BitYUV ? 1 : 0;
}

void cn_dl_output_stats(void *handle, uint64_t *completed, uint64_t *late, uint64_t *dropped) {
    DLOutput *o = (DLOutput *)handle;
    std::lock_guard<std::mutex> g(o->lock);
    *completed = o->completed;
    *late = o->late;
    *dropped = o->dropped;
}

/// The SDK's result of the call that made the last frame fail.
unsigned cn_dl_output_result(void *handle) { return (unsigned)((DLOutput *)handle)->result; }

void cn_dl_output_close(void *handle) { close_output((DLOutput *)handle); }

} // extern "C"

// ---- configuration (the DeckLink wizard) --------------------------------------------------------------------

static int64_t attr_int(IDeckLink *d, BMDDeckLinkAttributeID id, int64_t fallback) {
    int64_t v = fallback;
    IDeckLinkProfileAttributes *attr = nullptr;
    if (d->QueryInterface(IID_IDeckLinkProfileAttributes, (void **)&attr) == S_OK) {
        if (attr->GetInt(id, &v) != S_OK) v = fallback;
        attr->Release();
    }
    return v;
}

static std::string model_name(IDeckLink *d) {
    std::string name;
    IDeckLinkProfileAttributes *attr = nullptr;
    if (d->QueryInterface(IID_IDeckLinkProfileAttributes, (void **)&attr) == S_OK) {
        DLString s = nullptr;
        if (attr->GetString(BMDDeckLinkModelName, &s) == S_OK) name = to_std(s);
        attr->Release();
    }
    return name;
}

static int64_t profile_id(IDeckLinkProfile *p) {
    int64_t v = 0;
    IDeckLinkProfileAttributes *attr = nullptr;
    if (p->QueryInterface(IID_IDeckLinkProfileAttributes, (void **)&attr) == S_OK) {
        if (attr->GetInt(BMDDeckLinkProfileID, &v) != S_OK) v = 0;
        attr->Release();
    }
    return v;
}

extern "C" {

/// Tab-separated lines (malloc'd, free with cn_dl_free):
///   device  index  display name  model  sub-device index  sub-devices  duplex  profile  ext-key  int-key  playback  persistent id
///   profile index  profile id  active
/// Four-character codes as text (duplex "dxfu"/"dxha"/…, profile "4dhd"/"2dfd"/…).
char *cn_dl_describe(void) {
    std::string out;
    std::vector<IDeckLink *> devs = devices();
    for (size_t i = 0; i < devs.size(); i++) {
        IDeckLink *d = devs[i];
        int64_t io = attr_int(d, BMDDeckLinkVideoIOSupport, 0);
        out += "device\t" + std::to_string(i) + "\t" + device_name(d) + "\t" + model_name(d) + "\t" +
               std::to_string(attr_int(d, BMDDeckLinkSubDeviceIndex, 0)) + "\t" +
               std::to_string(attr_int(d, BMDDeckLinkNumberOfSubDevices, 1)) + "\t" +
               fourcc((uint32_t)attr_int(d, BMDDeckLinkDuplex, 0)) + "\t" +
               fourcc((uint32_t)attr_int(d, BMDDeckLinkProfileID, 0)) + "\t" +
               (attr_flag(d, BMDDeckLinkSupportsExternalKeying) ? "1" : "0") + "\t" +
               (attr_flag(d, BMDDeckLinkSupportsInternalKeying) ? "1" : "0") + "\t" +
               ((io & bmdDeviceSupportsPlayback) ? "1" : "0") + "\t" +
               std::to_string(attr_int(d, BMDDeckLinkPersistentID, 0)) + "\n";
        IDeckLinkProfileManager *pm = nullptr;
        if (d->QueryInterface(IID_IDeckLinkProfileManager, (void **)&pm) == S_OK) {
            IDeckLinkProfileIterator *it = nullptr;
            if (pm->GetProfiles(&it) == S_OK) {
                IDeckLinkProfile *p = nullptr;
                while (it->Next(&p) == S_OK) {
                    bool active = false;
                    p->IsActive(&active);
                    out += "profile\t" + std::to_string(i) + "\t" + fourcc((uint32_t)profile_id(p)) + "\t" + (active ? "1" : "0") + "\n";
                    p->Release();
                }
                it->Release();
            }
            pm->Release();
        }
        d->Release();
    }
    return strdup(out.c_str());
}

/// Activates profile `id` (four-character code, e.g. "2dfd") on device `index`; this changes the card for every
/// application. Waits up to 5 s for the switch. Returns 0 on success.
int cn_dl_set_profile(int index, const char *id, char *err, int errlen) {
    std::vector<IDeckLink *> devs = devices();
    if (index < 0 || (size_t)index >= devs.size()) {
        for (IDeckLink *d : devs) d->Release();
        set_err(err, errlen, "no such device");
        return 1;
    }
    uint32_t want = ((uint32_t)(unsigned char)id[0] << 24) | ((uint32_t)(unsigned char)id[1] << 16) |
                    ((uint32_t)(unsigned char)id[2] << 8) | (uint32_t)(unsigned char)id[3];
    IDeckLinkProfileManager *pm = nullptr;
    int rc = 2;
    if (devs[index]->QueryInterface(IID_IDeckLinkProfileManager, (void **)&pm) == S_OK) {
        IDeckLinkProfile *p = nullptr;
        if (pm->GetProfile((BMDProfileID)want, &p) == S_OK) {
            if (p->SetActive() == S_OK) {
                for (int t = 0; t < 50; t++) {
                    bool active = false;
                    if (p->IsActive(&active) == S_OK && active) {
                        rc = 0;
                        break;
                    }
                    std::this_thread::sleep_for(std::chrono::milliseconds(100));
                }
                if (rc) set_err(err, errlen, "the card did not switch within 5 s (is another application using it?)");
            } else {
                set_err(err, errlen, "the driver refused the profile change (stop other applications using the card)");
            }
            p->Release();
        } else {
            set_err(err, errlen, std::string("the device has no profile ") + id);
        }
        pm->Release();
    } else {
        set_err(err, errlen, "the device has no profiles");
    }
    all_devices().watch.stale = true; // another profile has other devices and modes
    for (IDeckLink *d : devs) d->Release();
    return rc;
}

} // extern "C"
