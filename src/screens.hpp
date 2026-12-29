#pragma once
#include "engine.hpp"
#include <windows.h>

namespace abw {
void paintOutput(HDC, RECT, bool stage);

namespace screen_detail {
struct AudienceLoss {
    bool latched=false;
    void note(bool stage) noexcept { if(!stage)latched=true; }
    void apply(Engine& engine) noexcept {
        if(latched){latched=false;engine.disconnect();}
    }
};

struct PaintFrame {
    HWND window;
    PAINTSTRUCT ps{};
    HDC dc;
    explicit PaintFrame(HWND w) noexcept:window(w),dc(BeginPaint(w,&ps)){}
    PaintFrame(const PaintFrame&)=delete;
    PaintFrame& operator=(const PaintFrame&)=delete;
    ~PaintFrame(){if(dc) EndPaint(window,&ps);}
};

template<class Paint> void paintOrBlack(HDC dc,const RECT& bounds,Paint render) noexcept {
    if(!dc)return;
    const int saved=SaveDC(dc);
    if(saved!=0){
        bool good=false;
        try{render();good=true;}catch(...){}
        if(RestoreDC(dc,saved)&&good)return;
    }
    FillRect(dc,&bounds,static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH)));
}

struct TopologyEpoch {
    unsigned long long current = 0;
    auto snapshot() const { return current; }
    void advance() { ++current; }
    bool unchanged(unsigned long long snapshot) const { return current == snapshot; }
};

struct Display {
    std::wstring key;
    RECT bounds{};
    bool primary = false;
    std::wstring label;
    std::wstring interfaceId; // Win7 monitor interface; survives a GDI display alias change.
};

inline BOOL CALLBACK collect(HMONITOR handle, HDC, LPRECT, LPARAM context) {
    MONITORINFOEXW info{};
    info.cbSize = sizeof(info);
    if (!GetMonitorInfoW(handle, &info)) return FALSE;
    DISPLAY_DEVICEW device{};
    device.cb = sizeof(device);
    EnumDisplayDevicesW(info.szDevice, 0, &device, EDD_GET_DEVICE_INTERFACE_NAME);
    const auto& r = info.rcMonitor;
    std::wstring label = std::wstring(info.szDevice) + L"  " +
        std::to_wstring(r.right - r.left) + L" × " + std::to_wstring(r.bottom - r.top);
    const bool primary = (info.dwFlags & MONITORINFOF_PRIMARY) != 0;
    if (primary) label += L" (utama)";
    auto& list = *reinterpret_cast<std::vector<Display>*>(context);
    list.push_back({std::wstring(info.szDevice) + L"|" + device.DeviceID,
                    r, primary, std::move(label), device.DeviceID});
    return TRUE;
}

inline std::vector<Display> displays() {
    std::vector<Display> list;
    if (!EnumDisplayMonitors(nullptr, nullptr, collect, reinterpret_cast<LPARAM>(&list)))
        list.clear();
    return list;
}

inline bool sameId(const std::wstring& a,const std::wstring& b) {
    return !a.empty() && !b.empty() &&
        CompareStringOrdinal(a.c_str(), -1, b.c_str(), -1, TRUE) == CSTR_EQUAL;
}
inline bool samePhysical(const Display& a,const Display& b) {
    return sameId(a.key,b.key) || sameId(a.interfaceId,b.interfaceId);
}
inline bool reservedStage(const Display& candidate,const Display* reserved) {
    return reserved && (samePhysical(candidate,*reserved) ||
        candidate.interfaceId.empty() || reserved->interfaceId.empty());
}

// Re-read the physical destinations after the operator has closed the menu.
inline bool safe(const std::vector<Display>& current, const Display& selected,
                 RECT owner, const Display* occupied, bool primaryAck) {
    RECT overlap{};
    if (selected.key.empty() || IsRectEmpty(&owner) ||
        IsRectEmpty(&selected.bounds) || IntersectRect(&overlap, &owner, &selected.bounds) ||
        (selected.primary && !primaryAck)) return false;
    if (occupied && (samePhysical(*occupied,selected) ||
                     IntersectRect(&overlap, &occupied->bounds, &selected.bounds))) return false;
    std::size_t matching = 0;
    for (const auto& m : current) {
        if (!samePhysical(m,selected)) {
            // Logical overlap can represent cloned scan-out: don't guess the hardware destination.
            if (IntersectRect(&overlap,&m.bounds,&selected.bounds)) return false;
            continue;
        }
        if (!sameId(m.key,selected.key) || m.primary != selected.primary ||
            !EqualRect(&m.bounds,&selected.bounds)) return false;
        ++matching;
    }
    return matching == 1;
}

// A transient disconnect can leave the same key and bounds at the next poll.
inline bool requiresReselect(bool invalid, const std::vector<Display>& current,
                             const Display& target, RECT owner, RECT window,
                             const Display* occupied) {
    return invalid || !EqualRect(&window, &target.bounds) ||
           !safe(current, target, owner, occupied, true);
}
} // namespace screen_detail

class Screens {
    using Display = screen_detail::Display;
    struct Output {
        bool stage = false;
        HWND window = nullptr;
        Display target{};
        bool invalid = false;
        std::optional<Display> reservation;
        screen_detail::AudienceLoss loss;
        void invalidate() noexcept { invalid=true; loss.note(stage); }
        void close() {
            if (window) DestroyWindow(window);
            window = nullptr;
            invalid = false;
            target = {};
        }
    };
    Output audience, stage{true};
    ULONGLONG checked = 0;
    bool choosing = false;
    screen_detail::TopologyEpoch topology;

    static LRESULT CALLBACK procedure(HWND hwnd, UINT message, WPARAM wp, LPARAM lp) {
        auto* out = reinterpret_cast<Output*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
        if (message == WM_NCCREATE) {
            out = static_cast<Output*>(reinterpret_cast<CREATESTRUCTW*>(lp)->lpCreateParams);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(out));
        }
        if (!out) return DefWindowProcW(hwnd, message, wp, lp);
        switch (message) {
        case WM_DISPLAYCHANGE:
            // Windows can move a fullscreen window to the laptop before the next tick.
            out->invalidate();
            ShowWindow(hwnd, SW_HIDE);
            return 0;
        case WM_CLOSE:
            if (out->stage && !out->invalid) out->reservation.reset();
            break;
        case WM_KEYDOWN:
            if (out->stage && wp == VK_ESCAPE) { if (!out->invalid) out->reservation.reset(); DestroyWindow(hwnd); return 0; }
            break;
        case WM_ERASEBKGND: return 1;
        case WM_PAINT: {
            screen_detail::PaintFrame paint(hwnd);
            RECT client{};
            GetClientRect(hwnd, &client);
            RECT actual{};
            if (!GetWindowRect(hwnd, &actual) || !EqualRect(&actual, &out->target.bounds))
                out->invalidate();
            if(out->invalid){
                if(paint.dc) FillRect(paint.dc,&client,static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH)));
            }else screen_detail::paintOrBlack(paint.dc,client,[&]{paintOutput(paint.dc,client,out->stage);});
            return 0;
        }
        case WM_NCDESTROY:
            out->window = nullptr;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            break;
        }
        return DefWindowProcW(hwnd, message, wp, lp);
    }

    static bool open(Output& out, const Display& target) {
        WNDCLASSW wc{};
        wc.hInstance = GetModuleHandleW(nullptr);
        wc.lpfnWndProc = procedure;
        wc.lpszClassName = L"ABWWorshipOutputV2";
        wc.hbrBackground = static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH));
        if (!RegisterClassW(&wc) && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) return false;
        out.target = target;
        out.invalid = false;
        const auto& r = target.bounds;
        out.window = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, wc.lpszClassName,
            out.stage ? L"Panggung" : L"Audiens", WS_POPUP, r.left, r.top,
            r.right-r.left, r.bottom-r.top, nullptr, nullptr, wc.hInstance, &out);
        if (!out.window) return false;
        if (!SetWindowPos(out.window, HWND_TOPMOST, r.left, r.top,
            r.right-r.left, r.bottom-r.top, SWP_NOACTIVATE | SWP_SHOWWINDOW) || !out.window || out.invalid) {
            out.close();
            return false;
        }
        return true;
    }

    static RECT bounds(HWND owner) {
        RECT rect{};
        GetWindowRect(owner, &rect);
        return rect;
    }

    static RECT operatorZone(HWND owner) {
        MONITORINFO m{};
        m.cbSize=sizeof(m);
        const auto handle=MonitorFromWindow(owner,MONITOR_DEFAULTTONULL);
        // Use the entire physical monitor, not rcWork or the window's restored
        // client area: taskbars/margins still belong to the operator display.
        if (handle && GetMonitorInfoW(handle,&m)) {
            const RECT window=bounds(owner);
            RECT zone{};
            // Full operator screen plus any visible part on an adjacent display.
            if (!IsIconic(owner) && UnionRect(&zone,&m.rcMonitor,&window)) return zone;
            return m.rcMonitor;
        }
        return {}; // No reliable operator monitor: fail closed.
    }

    void toggle(HWND owner, Engine& engine, Output& out, const Output& other) {
        if (choosing) return;
        refresh(owner,engine);
        if (out.window) {
            if (out.invalid && !out.stage) engine.disconnect();
            if (out.stage && !out.invalid) out.reservation.reset();
            out.close();
            return;
        }
        choosing = true;
        struct Guard { bool& flag; ~Guard(){flag=false;} } guard{choosing};
        const auto epoch = topology.snapshot();
        const auto list = screen_detail::displays();
        const auto desk = operatorZone(owner);
        const auto occupied = [&]() -> const Display* { return other.window ? &other.target : nullptr; };
        const auto blocked = [&](const Display& m) {
            return !out.stage && (!other.window || other.invalid) && other.reservation &&
                screen_detail::reservedStage(m,&*other.reservation);
        };
        HMENU menu = CreatePopupMenu();
        if (!menu) return;
        for (size_t i=0; i<list.size(); ++i) {
            if (!blocked(list[i]) && screen_detail::safe(list, list[i], desk, occupied(), true))
                AppendMenuW(menu, MF_STRING, i+1, list[i].label.c_str());
        }
        const UINT releaseStage = static_cast<UINT>(list.size()+1);
        if (out.stage && out.reservation)
            AppendMenuW(menu, MF_STRING, releaseStage, L"Lepas pilihan layar Panggung");
        if (GetMenuItemCount(menu) <= 0) {
            DestroyMenu(menu);
            const auto message=(!out.stage && (!other.window || other.invalid) && other.reservation)
                ? L"Tujuan Audiens belum aman. Jika layar sebelumnya bukan lagi Panggung, buka Panggung lalu pilih Lepas pilihan layar Panggung."
                : L"Hubungkan layar terpisah dan pilih Perluas di Windows.";
            MessageBoxW(owner, message,
                out.stage ? L"Panggung" : L"Audiens", MB_OK | MB_ICONINFORMATION);
            return;
        }
        POINT cursor{};
        GetCursorPos(&cursor);
        const UINT command = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY,
            cursor.x, cursor.y, 0, owner, nullptr);
        DestroyMenu(menu);
        if (command==releaseStage && out.stage && out.reservation) {
            if (MessageBoxW(owner,L"Lepas pilihan layar Panggung sebelumnya?",L"Panggung",
                MB_YESNO | MB_DEFBUTTON2)==IDYES) out.reservation.reset();
            return;
        }
        if (!command || command > list.size()) return;
        const auto& selected = list[command-1];
        const auto title = out.stage ? L"Tampilkan Panggung" : (engine.pending ? L"Pulihkan Audiens" : L"Tampilkan Audiens");
        if (MessageBoxW(owner, (L"Konfirmasi tujuan " + selected.label + L"?").c_str(),
            title, MB_YESNO | MB_DEFBUTTON2) != IDYES) return;
        if (selected.primary && MessageBoxW(owner, L"Izinkan penggunaan monitor utama?",
            title, MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) != IDYES) return;
        if (!topology.unchanged(epoch) || blocked(selected) ||
            !screen_detail::safe(screen_detail::displays(), selected, operatorZone(owner),
                                 occupied(), true) || !open(out, selected) ||
            !topology.unchanged(epoch)) {
            out.close();
            MessageBoxW(owner, L"Tujuan tidak tersedia. Pilih ulang layar.", title, MB_ICONWARNING);
            return;
        }
        if (out.stage) out.reservation=selected;
        else if (engine.pending) engine.recover(false,false,selected.primary,true);
    }

public:
    Screens() = default;
    Screens(const Screens&) = delete;
    Screens& operator=(const Screens&) = delete;
    ~Screens() { audience.close(); stage.close(); }
    bool audienceOpen() const { return audience.window && !audience.invalid; }
    bool stageOpen() const { return stage.window && !stage.invalid; }
    void toggleAudience(HWND owner, Engine& e) { toggle(owner,e,audience,stage); }
    void toggleStage(HWND owner, Engine& e) { toggle(owner,e,stage,audience); }
    void displayChange(HWND owner, Engine& engine) {
        topology.advance();
        if (audience.window) audience.invalidate();
        if (stage.window) stage.invalidate();
        refresh(owner,engine);
    }
    void refresh(HWND owner, Engine& engine) {
        // WM_NCDESTROY can clear the HWND before the operator consumes a display change.
        audience.loss.apply(engine);
        if (!audience.window && !stage.window) return;
        const auto now = GetTickCount64();
        if (audience.invalid || stage.invalid || now-checked >= 300) {
            checked = now;
            const auto current = screen_detail::displays();
            const auto desk = operatorZone(owner);
            const auto audienceTarget = audience.window ? &audience.target : nullptr;
            const auto stageTarget = stage.window ? &stage.target : nullptr;
            const auto lost = [&](const Output& out, const Display* occupied) {
                return out.window && screen_detail::requiresReselect(out.invalid, current,
                    out.target, desk, bounds(out.window), occupied);
            };
            const bool audienceLost = lost(audience, stageTarget);
            const bool stageLost = lost(stage, audienceTarget);
            if (audienceLost) {
                engine.disconnect();
                audience.close();
            }
            if (stageLost) stage.close();
        }
        if (audienceOpen()) InvalidateRect(audience.window, nullptr, FALSE);
        if (stageOpen()) InvalidateRect(stage.window, nullptr, FALSE);
    }
};
}
