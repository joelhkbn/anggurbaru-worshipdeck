#pragma once
#include <windows.h>

namespace abw::operator_dpi {
// Intentionally resolve newer User32 APIs at runtime: neither is a Win7 import.
using SetAwareness = BOOL (WINAPI *)(HANDLE);
using DpiForWindow = UINT (WINAPI *)(HWND);
enum class Awareness { perMonitorV2, system, preconfigured, unchanged };
inline Awareness optInBeforeWindows() noexcept {
    if (const HMODULE user32=GetModuleHandleW(L"user32.dll")) {
        const auto set=reinterpret_cast<SetAwareness>(GetProcAddress(user32,"SetProcessDpiAwarenessContext"));
        if(set) {
            // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 is opaque pointer (-4).
            if(set(reinterpret_cast<HANDLE>(static_cast<INT_PTR>(-4))))return Awareness::perMonitorV2;
            if(GetLastError()==ERROR_ACCESS_DENIED)return Awareness::preconfigured;
        }
    }
    if(IsProcessDPIAware())return Awareness::preconfigured;
    return SetProcessDPIAware()?Awareness::system:Awareness::unchanged;
}
constexpr UINT sanitize(UINT dpi) noexcept {return dpi>=48 && dpi<=768?dpi:96;}
constexpr int scale(int dip,UINT dpi) noexcept {
    const auto v=static_cast<long long>(dip)*sanitize(dpi);
    return static_cast<int>((v+(v<0?-48:48))/96);
}
inline UINT windowDpi(HWND hwnd) noexcept {
    static const auto modern=[]() noexcept -> DpiForWindow {
        const HMODULE user32=GetModuleHandleW(L"user32.dll");
        return user32?reinterpret_cast<DpiForWindow>(GetProcAddress(user32,"GetDpiForWindow")):nullptr;
    }();
    if(hwnd && modern)if(const UINT dpi=modern(hwnd))return sanitize(dpi);
    HDC dc=GetDC(hwnd);
    if(!dc)return 96;
    const int dpi=GetDeviceCaps(dc,LOGPIXELSX);
    ReleaseDC(hwnd,dc);
    return dpi>0?sanitize(static_cast<UINT>(dpi)):96;
}
inline constexpr UINT changedMessage=0x02E0; // WM_DPICHANGED
constexpr UINT changedDpi(WPARAM w) noexcept {return sanitize(LOWORD(w));}
inline bool applySuggestedRect(HWND hwnd,LPARAM param) noexcept {
    const auto* r=reinterpret_cast<const RECT*>(param);
    if(!hwnd || !r || r->right<=r->left || r->bottom<=r->top)return false;
    return SetWindowPos(hwnd,nullptr,r->left,r->top,r->right-r->left,r->bottom-r->top,
                        SWP_NOZORDER|SWP_NOACTIVATE)!=FALSE;
}
} // namespace abw::operator_dpi
