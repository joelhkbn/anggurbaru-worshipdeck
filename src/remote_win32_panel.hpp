#pragma once
#include "remote_panel.hpp"
#include "remote_panel_layout.hpp"
#include "remote_qr4.hpp"
#include <windows.h>
#include <array>
#include <climits>
#include <stdexcept>

namespace abw::remote {
// Native modeless owned tool window. No constructor or show() starts a server.
// Host wires a menu/toolbar command to show(), and owner engine mutations to sync().
template<class Transport = WinSockRemoteTransport>
class Win32RemotePanel {
public:
    static constexpr UINT action_open_from_main=800;
    static constexpr UINT msg_wake=WM_APP+73;
    static constexpr int modules=33, quiet=4;
    using Matrix=RemoteQrMatrix;
    using Encode=std::function<bool(std::string_view,Matrix&)>;
    using LiveMoved=std::function<void()>;
    using RefreshRoute=std::function<bool()>; // UI owner refreshes hold before exposing controls.
    using PreviewCatalog=typename RemotePanel<Transport>::PreviewCatalog;
private:
    enum : int { Heading=801, Hint, Adapters, Certify, Refresh, StartStop, Monitor, Operator,
                 Enable, QrCaption, EnablePreviewSelection, Count };
    inline static constexpr wchar_t class_name[]=L"ABW_RemotePanel_v2_Scratch";
    static constexpr UINT_PTR timer_id=1;
    HWND hwnd_=nullptr, owner_=nullptr;
    std::array<HWND,Count-Heading> ctrl_{};
    HFONT font_=nullptr, title_font_=nullptr;
    unsigned dpi_=96;
    int scroll_=0;
    std::optional<Role> displayed_;
    Matrix matrix_{};
    std::vector<typename RemotePanel<Transport>::Row> labels_;
    RemotePanel<Transport> panel_;
    const Encode encoder_;
    const LiveMoved moved_;
    const FillRandom fill_;
    const RefreshRoute refresh_route_;
    const PreviewCatalog preview_catalog_;
    const PreviewApply preview_apply_;
    bool preview_available() const { return static_cast<bool>(preview_catalog_)&&static_cast<bool>(preview_apply_); }
    bool route_ready_=true, owner_enabled_=true;
    bool navigation_gate() {
        const bool previous_route=route_ready_, previous_owner=owner_enabled_;
        try { route_ready_=!refresh_route_||refresh_route_(); }
        catch(...) { route_ready_=false; }
        owner_enabled_=!owner_||IsWindowEnabled(owner_);
        const bool allowed=route_ready_&&owner_enabled_;
        const auto v=panel_.view();
        const bool disarm=!allowed&&(v.allow_navigation||v.preview_selection_allowed);
        if(disarm) {
            // Drop both pending actions on hold/modal; do not silently restore either permission.
            if(v.preview_selection_allowed) panel_.choose_preview_selection(false);
            if(v.allow_navigation) panel_.choose_navigation(false);
        }
        if(disarm||previous_route!=route_ready_||previous_owner!=owner_enabled_)render();
        return allowed;
    }
    static LRESULT CALLBACK procedure(HWND w, UINT m, WPARAM wp, LPARAM lp) noexcept {
        auto* self=reinterpret_cast<Win32RemotePanel*>(GetWindowLongPtrW(w,GWLP_USERDATA));
        if(m==WM_NCCREATE) {
            self=static_cast<Win32RemotePanel*>(reinterpret_cast<CREATESTRUCTW*>(lp)->lpCreateParams);
            self->hwnd_=w;
            SetWindowLongPtrW(w,GWLP_USERDATA,reinterpret_cast<LONG_PTR>(self));
        }
        if(!self) return DefWindowProcW(w,m,wp,lp);
        try { return self->win(m,wp,lp); }
        catch (...) {
            // Never show or log request/QR bytes. Fail closed.
            self->panel_.click_stop();
            self->clear_qr();
            if(m==WM_CREATE) return -1;
            if(m!=WM_DESTROY && m!=WM_NCDESTROY) {
                if(self->handle(Hint)) SetWindowTextW(self->handle(Hint),L"Remote HP dihentikan karena terjadi kesalahan.");
                PostMessageW(w,WM_CLOSE,0,0);
            }
            return 0;
        }
    }
    HWND& handle(int id) { return ctrl_[static_cast<std::size_t>(id-Heading)]; }
    int px(int n) const { return MulDiv(n,static_cast<int>(dpi_),96); }
    void clear_qr() {
        SecureZeroMemory(matrix_.data(),matrix_.size());
        displayed_.reset();
    }
    int qr_height() const { return displayed_ ? px(246) : 0; }
    HWND control(int id,const wchar_t* cls,const wchar_t* title,DWORD flags) {
        auto v=CreateWindowExW((id==Adapters ? WS_EX_CLIENTEDGE : 0),cls,title,
            WS_CHILD|flags,0,0,0,0,hwnd_,reinterpret_cast<HMENU>(static_cast<INT_PTR>(id)),
            GetModuleHandleW(nullptr),nullptr);
        handle(id)=v;
        if (!v) throw std::runtime_error("native control unavailable");
        return v;
    }
    void create_children() {
        control(Heading,L"STATIC",L"",SS_NOPREFIX);
        control(Hint,L"STATIC",L"",SS_NOPREFIX);
        control(Adapters,L"LISTBOX",L"",WS_TABSTOP|LBS_NOTIFY|LBS_NOINTEGRALHEIGHT|WS_VSCROLL);
        control(Certify,L"BUTTON",L"Ini &hotspot khusus tim",WS_TABSTOP|BS_AUTOCHECKBOX|BS_MULTILINE);
        control(Refresh,L"BUTTON",L"&Cari hotspot",WS_TABSTOP|BS_PUSHBUTTON);
        control(StartStop,L"BUTTON",L"&Mulai",WS_TABSTOP|BS_DEFPUSHBUTTON);
        control(Monitor,L"BUTTON",L"QR &Monitor\nLihat status",WS_TABSTOP|BS_PUSHBUTTON|BS_MULTILINE);
        control(Operator,L"BUTTON",L"QR &Operator\nGeser slide jika diizinkan",WS_TABSTOP|BS_PUSHBUTTON|BS_MULTILINE);
        control(Enable,L"BUTTON",L"&Izinkan HP geser slide Live",WS_TABSTOP|BS_AUTOCHECKBOX|BS_MULTILINE);
        control(QrCaption,L"STATIC",L"",SS_NOPREFIX|SS_CENTER);
        control(EnablePreviewSelection,L"BUTTON",L"Izinkan pilih &lagu && latar untuk Preview",WS_TABSTOP|BS_AUTOCHECKBOX|BS_MULTILINE);
    }
    void set_fonts() {
        LOGFONTW lf{};
        auto sys=static_cast<HFONT>(GetStockObject(DEFAULT_GUI_FONT));
        GetObjectW(sys,sizeof(lf),&lf);
        lf.lfHeight=-px(16); lf.lfWeight=FW_NORMAL;
        auto font=CreateFontIndirectW(&lf);
        lf.lfHeight=-px(25); lf.lfWeight=FW_SEMIBOLD;
        auto title=CreateFontIndirectW(&lf);
        for(int i=Heading;i<Count;++i)
            SendMessageW(handle(i),WM_SETFONT,reinterpret_cast<WPARAM>(i==Heading?(title?title:sys):(font?font:sys)),FALSE);
        if(font_) DeleteObject(font_); if(title_font_) DeleteObject(title_font_);
        font_=font; title_font_=title;
    }
    PanelLayout grid() const {
        RECT r{}; GetClientRect(hwnd_,&r);
        return remote_panel_layout(r.right,r.bottom,dpi_,panel_.view().can_stop,preview_available());
    }
    void move(int id,PanelRect r,bool visible) {
        ShowWindow(handle(id),visible?SW_SHOWNA:SW_HIDE);
        if(visible) MoveWindow(handle(id),r.x,r.y-scroll_,r.w,r.h,TRUE);
    }
    void layout() {
        if (!handle(Heading)) return;
        const auto g=grid();
        RECT r{}; GetClientRect(hwnd_,&r);
        SCROLLINFO si{sizeof(SCROLLINFO), SIF_RANGE|SIF_PAGE|SIF_POS,0,
            g.content_height+qr_height()-1,static_cast<UINT>(r.bottom),scroll_,0};
        SetScrollInfo(hwnd_,SB_VERT,&si,TRUE);
        scroll_=GetScrollPos(hwnd_,SB_VERT);
        const bool active=panel_.view().can_stop;
        move(Heading,g.heading,true); move(Hint,g.hint,true);
        move(Adapters,g.list,!active); move(Certify,g.certify,!active);
        const auto gap=px(12), half=std::max(0,(g.actions.w-gap)/2);
        move(Refresh,{g.actions.x,g.actions.y,half,g.actions.h},!active);
        move(StartStop,{active?g.actions.x:g.actions.x+half+gap,g.actions.y,
                        active?g.actions.w:half,g.actions.h},true);
        move(Monitor,g.monitor,active); move(Operator,g.oper,active);
        move(Enable,g.navigation,active);
        move(EnablePreviewSelection,g.preview_selection,active&&preview_available());
        move(QrCaption,{g.actions.x,g.actions.y+g.actions.h+px(14),g.actions.w,px(24)},active&&displayed_.has_value());
        InvalidateRect(hwnd_,nullptr,TRUE);
    }
    void render() {
        const auto v=panel_.view();
        if(!v.can_stop) clear_qr();
        SetWindowTextW(handle(Heading),v.heading.data());
        std::wstring message(v.hint);
        if(v.can_stop) {
            if(!route_ready_)message=L"Audiens tertahan. Pulihkan di laptop, lalu izinkan kendali HP lagi.";
            message=panel_.selected_label()+L"\n"+message;
        }
        SetWindowTextW(handle(Hint),message.c_str());
        SetWindowTextW(handle(StartStop),v.can_stop?L"&Hentikan Remote HP":L"&Mulai");
        EnableWindow(handle(Certify),v.can_certify); EnableWindow(handle(StartStop),v.can_stop||v.can_start);
        const bool can_control=v.can_stop&&route_ready_&&(!owner_||IsWindowEnabled(owner_));
        EnableWindow(handle(Enable),can_control);
        EnableWindow(handle(EnablePreviewSelection),can_control&&preview_available());
        EnableWindow(handle(Monitor),v.can_show_monitor_qr&&static_cast<bool>(encoder_));
        EnableWindow(handle(Operator),v.can_show_operator_qr&&static_cast<bool>(encoder_));
        SendMessageW(handle(Certify),BM_SETCHECK,v.can_start?BST_CHECKED:BST_UNCHECKED,0);
        SendMessageW(handle(Enable),BM_SETCHECK,v.allow_navigation?BST_CHECKED:BST_UNCHECKED,0);
        SendMessageW(handle(EnablePreviewSelection),BM_SETCHECK,v.preview_selection_allowed?BST_CHECKED:BST_UNCHECKED,0);
        layout();
    }
    void reset_list() {
        labels_=panel_.rows();
        SendMessageW(handle(Adapters),LB_RESETCONTENT,0,0);
        for(const auto& row:labels_) SendMessageW(handle(Adapters),LB_ADDSTRING,0,reinterpret_cast<LPARAM>(row.label.c_str()));
    }
    void command(int id,int notification) {
        if(id==Adapters&&notification==LBN_SELCHANGE) {
            const auto n=SendMessageW(handle(Adapters),LB_GETCURSEL,0,0);
            if(n>=0&&static_cast<std::size_t>(n)<labels_.size()) {
                const auto& label=labels_[static_cast<std::size_t>(n)];
                panel_.pick(label.ordinal,label.generation);
            }
        } else if(notification==BN_CLICKED) {
            switch(id) {
            case Refresh: panel_.refresh(); reset_list(); scroll_=0;
                SetFocus(labels_.empty()?handle(Refresh):handle(Adapters)); break;
            case Certify: panel_.certify_isolated(SendMessageW(handle(Certify),BM_GETCHECK,0,0)==BST_CHECKED); break;
            case StartStop:
                clear_qr();
                if(panel_.view().can_stop) { panel_.click_stop(); reset_list(); render(); SetFocus(handle(Refresh)); }
                else {
                    navigation_gate();
                    if(panel_.click_start(fill_)) { render(); SetFocus(handle(route_ready_?Enable:Monitor)); }
                }
                scroll_=0; break;
            case Enable: {
                const bool requested=SendMessageW(handle(Enable),BM_GETCHECK,0,0)==BST_CHECKED;
                panel_.choose_navigation(navigation_gate()&&requested);
                break;
            }
            case EnablePreviewSelection: {
                const bool requested=SendMessageW(handle(EnablePreviewSelection),BM_GETCHECK,0,0)==BST_CHECKED;
                const bool allowed=navigation_gate();
                panel_.choose_preview_selection(allowed&&requested,preview_catalog_,preview_apply_);
                break;
            }
            case Monitor: case Operator: {
                navigation_gate();
                const auto role=id==Monitor?Role::Viewer:Role::Operator;
                clear_qr();
                if(encoder_&&panel_.show_qr(role,[&](Role,std::string_view bytes){ return encoder_(bytes,matrix_); })) {
                    displayed_=role;
                    SetWindowTextW(handle(QrCaption),role==Role::Viewer?L"Pindai QR Monitor":L"Pindai QR Operator");
                    scroll_=INT_MAX; // Scroll directly to QR; clamped in layout.
                } else {
                    SecureZeroMemory(matrix_.data(),matrix_.size());
                    render();
                    if(panel_.view().can_stop) SetWindowTextW(handle(Hint),L"QR belum bisa ditampilkan. Periksa kembali sesi di laptop.");
                    return;
                }
                break;
            }
            default: return;
            }
        }
        render();
    }
    void paint() {
        PAINTSTRUCT ps{}; auto dc=BeginPaint(hwnd_,&ps);
        if(displayed_) {
            const auto g=grid();
            const auto cell=std::max(1,std::min(px(5),g.actions.w/(modules+2*quiet)));
            const auto size=cell*(modules+2*quiet);
            const auto x=g.actions.x+(g.actions.w-size)/2;
            const auto y=g.actions.y+g.actions.h+px(43)-scroll_;
            RECT white{x,y,x+size,y+size}; FillRect(dc,&white,static_cast<HBRUSH>(GetStockObject(WHITE_BRUSH)));
            auto black=static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH));
            for(int i=0;i<modules;++i) for(int j=0;j<modules;++j)
                if(matrix_[static_cast<std::size_t>(i*modules+j)]) {
                    const int l=x+(j+quiet)*cell,t=y+(i+quiet)*cell;
                    RECT mark{l,t,l+cell,t+cell}; FillRect(dc,&mark,black);
                }
        }
        EndPaint(hwnd_,&ps);
    }
    LRESULT win(UINT m, WPARAM wp, LPARAM lp) {
        switch(m) {
        case WM_CREATE: {
            auto dc=GetDC(hwnd_); if(dc) { dpi_=static_cast<unsigned>(GetDeviceCaps(dc,LOGPIXELSX)); ReleaseDC(hwnd_,dc); }
            create_children(); set_fonts(); render();
            return SetTimer(hwnd_,timer_id,500,nullptr) ? 0 : -1;
        }
        case WM_GETMINMAXINFO: {
            auto* limits=reinterpret_cast<MINMAXINFO*>(lp);
            if(limits) {
                limits->ptMinTrackSize.x=std::max<LONG>(limits->ptMinTrackSize.x,px(330));
                limits->ptMinTrackSize.y=std::max<LONG>(limits->ptMinTrackSize.y,px(380));
            }
            return 0;
        }
        case WM_SIZE: layout(); return 0;
        case WM_DPICHANGED: {
            dpi_=LOWORD(wp); set_fonts(); const auto* r=reinterpret_cast<const RECT*>(lp);
            SetWindowPos(hwnd_,nullptr,r->left,r->top,r->right-r->left,r->bottom-r->top,SWP_NOZORDER|SWP_NOACTIVATE);
            layout(); return 0;
        }
        case WM_COMMAND:
            if(!lp&&LOWORD(wp)==IDCANCEL) { DestroyWindow(hwnd_); return 0; }
            if(lp && reinterpret_cast<HWND>(lp)==GetDlgItem(hwnd_,LOWORD(wp))) command(LOWORD(wp),HIWORD(wp));
            return 0;
        case WM_TIMER:
            if(wp==timer_id && panel_.view().can_stop) {
                navigation_gate();
                if(!panel_.sync()) { clear_qr(); reset_list(); render(); SetFocus(handle(Refresh)); }
            }
            return 0;
        case msg_wake:
            if(!wp&&!lp) {
                const bool allowed=navigation_gate(); // Apply native loss latch before dequeue.
                if(!allowed){ sync(); return 0; }
                const auto action=panel_.ui_wake(0,0,RemoteEngineBridge::Clock::now());
                if(action.update_live_selection&&moved_) moved_();
                if(!panel_.view().can_stop) { clear_qr(); reset_list(); render(); SetFocus(handle(Refresh)); }
            }
            return 0;
        case WM_MOUSEWHEEL:
            scroll_=std::max(0,scroll_-static_cast<int>(static_cast<short>(HIWORD(wp)))/WHEEL_DELTA*px(44)); layout(); return 0;
        case WM_VSCROLL: {
            SCROLLINFO si{}; si.cbSize=sizeof(si); si.fMask=SIF_ALL; GetScrollInfo(hwnd_,SB_VERT,&si);
            switch(LOWORD(wp)) {
            case SB_LINEUP: scroll_-=px(44); break; case SB_LINEDOWN: scroll_+=px(44); break;
            case SB_PAGEUP: scroll_-=static_cast<int>(si.nPage); break;
            case SB_PAGEDOWN: scroll_+=static_cast<int>(si.nPage); break;
            case SB_THUMBTRACK: case SB_THUMBPOSITION: scroll_=si.nTrackPos; break;
            case SB_TOP: scroll_=0; break; case SB_BOTTOM: scroll_=si.nMax; break;
            default: break;
            }
            scroll_=std::max(0,scroll_); layout(); return 0;
        }
        case WM_PAINT: paint(); return 0;
        case WM_CLOSE: DestroyWindow(hwnd_); return 0;
        case WM_DESTROY: KillTimer(hwnd_,timer_id); panel_.click_stop(); clear_qr(); return 0;
        case WM_NCDESTROY: {
            const auto old=hwnd_; hwnd_=nullptr; ctrl_.fill(nullptr); scroll_=0; labels_.clear();
            SetWindowLongPtrW(old,GWLP_USERDATA,0); return DefWindowProcW(old,m,wp,lp);
        }
        default: return DefWindowProcW(hwnd_,m,wp,lp);
        }
    }
public:
    Win32RemotePanel(HWND owner,Engine& engine,typename RemotePanel<Transport>::Inventory scan,
                     Encode encoder=encode_remote_qr, LiveMoved moved={},FillRandom fill=system_fill, RefreshRoute refresh_route={},
                     PreviewCatalog preview_catalog={},PreviewApply preview_apply={})
        : owner_(owner), panel_(engine,std::move(scan),[this]{ PostMessageW(hwnd_,msg_wake,0,0); }),
          encoder_(std::move(encoder)), moved_(std::move(moved)), fill_(fill), refresh_route_(std::move(refresh_route)),
          preview_catalog_(std::move(preview_catalog)), preview_apply_(std::move(preview_apply)) {}
    ~Win32RemotePanel() {
        if(hwnd_) DestroyWindow(hwnd_);
        if(font_) DeleteObject(font_); if(title_font_) DeleteObject(title_font_);
    }
    HWND hwnd() const noexcept { return hwnd_; }
    bool show(bool visible=true) {
        if(!hwnd_) {
            auto instance=GetModuleHandleW(nullptr);
            WNDCLASSW wc{}; wc.lpfnWndProc=&procedure; wc.hInstance=instance; wc.lpszClassName=class_name;
            wc.hbrBackground=GetSysColorBrush(COLOR_WINDOW); wc.hCursor=LoadCursorW(nullptr,MAKEINTRESOURCEW(32512));
            if(!RegisterClassW(&wc)&&GetLastError()!=ERROR_CLASS_ALREADY_EXISTS) return false;
            if(!CreateWindowExW(WS_EX_DLGMODALFRAME|WS_EX_CONTROLPARENT, class_name,L"Remote HP",
                                WS_OVERLAPPEDWINDOW|WS_VSCROLL|WS_CLIPCHILDREN,
                                CW_USEDEFAULT,CW_USEDEFAULT,570,670,owner_,nullptr,instance,this)) return false;
        }
        if(visible) { ShowWindow(hwnd_,SW_SHOW); SetFocus(handle(Refresh)); }
        return true;
    }
    bool pretranslate(MSG& message) {
        return hwnd_&&IsWindowVisible(hwnd_)&&IsDialogMessageW(hwnd_, &message);
    }
    // A local edit invalidates the phone's published selection list instead of
    // silently replacing the live session's catalog or approving new entries.
    void invalidate_preview_catalog() {
        if(!hwnd_||!panel_.view().preview_selection_allowed)return;
        panel_.choose_preview_selection(false);
        render();
    }
    void sync(bool live_replaced=false) {
        if(!hwnd_||!panel_.view().can_stop)return;
        navigation_gate();
        if(!panel_.sync(live_replaced)) {
            clear_qr(); reset_list(); render(); SetFocus(handle(Refresh));
        }
    }
};
}



