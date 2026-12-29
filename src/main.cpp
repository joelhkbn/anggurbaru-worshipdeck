#include "remote_win32_panel.hpp"
#include "remote_owner_catalog.hpp"
#include "transition_present.hpp"
#include "transition_setting.hpp"
#include "engine.hpp"
#include "relink.hpp"
#include <set>
#include "library.hpp"
#include "player.hpp"
#include "screens.hpp"
#include <filesystem>
#include <memory>
#include <stdexcept>
#include <commdlg.h>
#include <commctrl.h>
#include <wincodec.h>
#include <wrl/client.h>
#include <fstream>
#include "operator.hpp"
#include "operator_shortcuts.hpp"
#include "operator_theme.hpp"
#include "operator_dpi.hpp"
#include "workspace_geometry.hpp"
#include "live_queue.hpp"
#include "ews_import.hpp"
#include "schedule_file.hpp"
#include "image_schedule_lease.hpp"
#include "restore_execute.hpp"
#include "restore_roots.hpp"
#include <objbase.h>
#include <future>
#include <thread>
using namespace abw;
namespace {
enum {RES=100,SCHED,PRE,LIVE,SONGS,BIBLE,MEDIA,ADD,REMOVE,GO,STOP,BEFORE,NEXT,BLACK,CLEAR,LOGO,AUDIENCE,STAGE,FIND,QUERY,SAVE,LOAD,PC,LC,STATUS,IMPORT_SONG,IMPORT_BIBLE,NEW_SONG,IMPORT_MEDIA,BACKGROUND,CHECK_SCHEDULE,MEDIA_DETAILS,IMPORT_EWS,LOAD_HISTORY,OPEN_SCHEDULE_FILE,SAVE_HISTORY,SAVE_SCHEDULE_FILE,QUEUE_UP,QUEUE_DOWN,QUEUE_DUPLICATE,RESTORE_DATABASE,RIGHT_MEDIA,RIGHT_BACKGROUND,RIGHT_IMPORT,RIGHT_PREPARE,RIGHT_FILTER,EDIT_SONG,SHOW_HELP,RESTORE_MEDIA,LIVE_ITEM_PREV,LIVE_ITEM_NEXT,OPEN_TEXT_SCHEDULE_FILE,RELINK_MEDIA,RELINK_BACKGROUND,QUEUE_PREPARE};
struct EwsDialog {
 const ews::Preview& data;
 HFONT font;
 HWND list{},detail{},summary{},accept{},cancel{};
 std::vector<size_t> selected;
 bool replacing=false;
 static constexpr int List=901,Detail=902,Summary=903;
 void refresh(){
  auto current=SendMessageW(list,LB_GETCARETINDEX,0,0);
  std::wstring t;
  size_t count=0;
  for(size_t i=0;i<data.rows.size();++i){
   if(SendMessageW(list,LB_GETSEL,i,0)<=0)continue;
   if(data.rows[i].status==ews::Status::Song)++count;
   else SendMessageW(list,LB_SETSEL,FALSE,i);
  }
  if(current>=0&&static_cast<size_t>(current)<data.rows.size()){
   const auto& row=data.rows[static_cast<size_t>(current)];
   t=row.title+L"\r\n\r\n";
   if(row.status!=ews::Status::Song)t+=row.kind+L"\r\n"+row.reason;
   else{
    t+=std::to_wstring(row.slides.size())+L" slide tersedia.";
    if(!row.author.empty())t+=L"\r\nPenulis: "+row.author;
    if(!row.copyright.empty())t+=L"\r\nHak cipta: "+row.copyright;
    if(!row.notes.empty())t+=L"\r\nCatatan: "+row.notes;
    t+=L"\r\n\r\n";
    if(!row.slides.empty()){
     t+=L"Slide 1\r\n";
     const auto& slide=row.slides.front();
     for(size_t i=0;i<slide.size()&&i<4000;++i){
      if(slide[i]==L'\n'&&(i==0||slide[i-1]!=L'\r'))t+=L'\r';
      t+=slide[i];
     }
    }
   }
  }
  SetWindowTextW(detail,t.c_str());
  SetWindowTextW(accept,((replacing?L"Buka ":L"Tambah ")+std::to_wstring(count)+L" lagu").c_str());
  EnableWindow(accept,count>0);
 }
 static LRESULT CALLBACK proc(HWND w,UINT m,WPARAM p,LPARAM l){
  auto* d=reinterpret_cast<EwsDialog*>(GetWindowLongPtrW(w,GWLP_USERDATA));
  if(m==WM_NCCREATE){
   d=static_cast<EwsDialog*>(reinterpret_cast<CREATESTRUCTW*>(l)->lpCreateParams);
   SetWindowLongPtrW(w,GWLP_USERDATA,reinterpret_cast<LONG_PTR>(d));
  }
  if(!d)return DefWindowProcW(w,m,p,l);
  switch(m){
  case WM_CREATE:{
   auto add=[&](DWORD ex,const wchar_t* cls,const wchar_t* title,DWORD flags,int id){
    auto h=CreateWindowExW(ex,cls,title,WS_CHILD|WS_VISIBLE|flags,0,0,0,0,w,
        reinterpret_cast<HMENU>(static_cast<INT_PTR>(id)),GetModuleHandleW(nullptr),nullptr);
    SendMessageW(h,WM_SETFONT,reinterpret_cast<WPARAM>(d->font),TRUE);return h;};
   d->summary=add(0,L"STATIC",L"",0,Summary);
   d->list=add(WS_EX_CLIENTEDGE,L"LISTBOX",L"",WS_TABSTOP|WS_VSCROLL|LBS_NOINTEGRALHEIGHT|LBS_NOTIFY|LBS_MULTIPLESEL,List);
   d->detail=add(WS_EX_CLIENTEDGE,L"EDIT",L"",WS_TABSTOP|WS_VSCROLL|ES_MULTILINE|ES_AUTOVSCROLL|ES_READONLY,Detail);
   d->accept=add(0,L"BUTTON",L"Tambah ke Jadwal",WS_TABSTOP|BS_DEFPUSHBUTTON,IDOK);
   d->cancel=add(0,L"BUTTON",L"Batal",WS_TABSTOP,IDCANCEL);
   size_t good=0,unsupported=0,bad=0;
   for(size_t i=0;i<d->data.rows.size();++i){
    const auto& row=d->data.rows[i];
    std::wstring prefix;
    if(row.status==ews::Status::Song){++good;prefix=L"Lagu";}
    else if(row.status==ews::Status::Unsupported){++unsupported;prefix=L"Lewati";}
    else{++bad;prefix=L"Tidak terbaca";}
    auto label=std::to_wstring(i+1)+L". ["+prefix+L"] "+row.title;
    SendMessageW(d->list,LB_ADDSTRING,0,reinterpret_cast<LPARAM>(label.c_str()));
    if(row.status==ews::Status::Song)SendMessageW(d->list,LB_SETSEL,TRUE,i);
   }
   auto msg=std::to_wstring(good)+L" lagu  |  "+std::to_wstring(unsupported)+L" dilewati  |  "+
    std::to_wstring(bad)+L" tidak terbaca. Klik lagu untuk pilih/batal pilih.\r\n"+
    (d->replacing?L"Jadwal kerja akan diganti. Preview, Live, pustaka lagu, dan berkas asli tidak berubah.":L"Hanya Jadwal kerja yang ditambah. Preview, Live, pustaka lagu, dan berkas asli tidak berubah.");
   SetWindowTextW(d->summary,msg.c_str());d->refresh();return 0;
  }
  case WM_SIZE:{
   RECT r{};GetClientRect(w,&r);const int mid=(r.right-36)/2;
   MoveWindow(d->summary,12,10,r.right-24,48,TRUE);
   MoveWindow(d->list,12,62,mid,r.bottom-114,TRUE);
   MoveWindow(d->detail,24+mid,62,mid,r.bottom-114,TRUE);
   MoveWindow(d->cancel,r.right-116,r.bottom-42,104,30,TRUE);
   MoveWindow(d->accept,r.right-310,r.bottom-42,186,30,TRUE);return 0;
  }
  case WM_GETMINMAXINFO:reinterpret_cast<MINMAXINFO*>(l)->ptMinTrackSize={610,345};return 0;
  case WM_COMMAND:
   if(LOWORD(p)==List){d->refresh();return 0;}
   if(LOWORD(p)==IDCANCEL){DestroyWindow(w);return 0;}
   if(LOWORD(p)==IDOK){
    for(size_t i=0;i<d->data.rows.size();++i)
     if(d->data.rows[i].status==ews::Status::Song&&SendMessageW(d->list,LB_GETSEL,i,0)>0)d->selected.push_back(i);
    if(!d->selected.empty())DestroyWindow(w);
    return 0;
   }break;
  case WM_CLOSE:DestroyWindow(w);return 0;
  }
  return DefWindowProcW(w,m,p,l);
 }
 std::vector<size_t> show(HWND owner){
  WNDCLASSW wc{};wc.hInstance=GetModuleHandleW(nullptr);wc.lpfnWndProc=proc;
  wc.lpszClassName=L"ABWEwsPreview";wc.hCursor=LoadCursorW(nullptr,IDC_ARROW);wc.hbrBackground=GetSysColorBrush(COLOR_BTNFACE);
  if(!RegisterClassW(&wc)&&GetLastError()!=ERROR_CLASS_ALREADY_EXISTS)return {};
  RECT rect{};GetWindowRect(owner,&rect);
  auto w=CreateWindowExW(WS_EX_DLGMODALFRAME|WS_EX_CONTROLPARENT,wc.lpszClassName,L"Pratinjau jadwal EasyWorship",
     WS_POPUP|WS_CAPTION|WS_SYSMENU|WS_THICKFRAME,(rect.left+rect.right-760)/2,(rect.top+rect.bottom-430)/2,760,430,
     owner,nullptr,wc.hInstance,this);
  if(!w)return {};
  EnableWindow(owner,FALSE);ShowWindow(w,SW_SHOW);SetFocus(list);
  MSG msg{};
  while(IsWindow(w)){
   auto result=GetMessageW(&msg,nullptr,0,0);
   if(result<=0){DestroyWindow(w);if(result==0)PostQuitMessage(static_cast<int>(msg.wParam));break;}
   if(msg.message==WM_KEYDOWN&&msg.wParam==VK_ESCAPE){DestroyWindow(w);continue;}
   if(msg.message==WM_KEYDOWN&&msg.wParam==VK_F6){SendMessageW(owner,WM_COMMAND,STOP,0);continue;}
   if(!IsDialogMessageW(w,&msg)){TranslateMessage(&msg);DispatchMessageW(&msg);}
  }
  EnableWindow(owner,TRUE);SetActiveWindow(owner);
  return std::move(selected);
 }
};

struct GalleryPoster {
 int row=-1;
 std::vector<BYTE> pixels;
};
inline constexpr UINT galleryW=56,galleryH=34;
GalleryPoster decodeGalleryPoster(int row,const std::wstring& path){
 GalleryPoster out{row,{}};
 if(!remote_owner::safeLocalImage(path))return out;
 WIN32_FILE_ATTRIBUTE_DATA info{};
 if(!GetFileAttributesExW(path.c_str(),GetFileExInfoStandard,&info)||
    info.nFileSizeHigh||info.nFileSizeLow>16*1024*1024)return out;
 using Microsoft::WRL::ComPtr;
 ComPtr<IWICImagingFactory> factory;
 ComPtr<IWICBitmapDecoder> decoder;
 ComPtr<IWICBitmapFrameDecode> source;
 ComPtr<IWICBitmapScaler> scaled;
 ComPtr<IWICFormatConverter> converted;
 if(FAILED(CoCreateInstance(CLSID_WICImagingFactory1,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&factory)))||
    FAILED(factory->CreateDecoderFromFilename(path.c_str(),nullptr,GENERIC_READ,WICDecodeMetadataCacheOnDemand,&decoder))||
    FAILED(decoder->GetFrame(0,&source)))return out;
 UINT sw=0,sh=0;
 if(FAILED(source->GetSize(&sw,&sh))||!sw||!sh||sw>8192||sh>8192||UINT64(sw)*sh>24000000)return out;
 const auto w=std::max(1U,std::min(galleryW,galleryH*sw/sh));
 const auto h=std::max(1U,std::min(galleryH,galleryW*sh/sw));
 if(FAILED(factory->CreateBitmapScaler(&scaled))||
    FAILED(scaled->Initialize(source.Get(),w,h,WICBitmapInterpolationModeLinear))||
    FAILED(factory->CreateFormatConverter(&converted))||
    FAILED(converted->Initialize(scaled.Get(),GUID_WICPixelFormat32bppBGR,WICBitmapDitherTypeNone,nullptr,0,WICBitmapPaletteTypeCustom)))return out;
 std::vector<BYTE> sourcePixels(w*h*4);
 if(FAILED(converted->CopyPixels(nullptr,w*4,static_cast<UINT>(sourcePixels.size()),sourcePixels.data())))return out;
 out.pixels.assign(galleryW*galleryH*4,30);
 for(UINT i=3;i<out.pixels.size();i+=4)out.pixels[i]=255;
 for(UINT y=0;y<h;++y){
  auto* at=out.pixels.data()+4*((y+(galleryH-h)/2)*galleryW+(galleryW-w)/2);
  const auto* src=sourcePixels.data()+4*y*w;
  for(UINT x=0;x<w;++x){std::copy_n(src+4*x,3,at+4*x);at[4*x+3]=255;}
 }
 return out;
}
std::wstring env(const wchar_t* var);
struct App {
 HWND win{},resource{},schedule{},preview{},live{},status{},query{},rightList{};
 HFONT font{},strong{}; HBRUSH panel{}; UINT dpi=96; operator_theme::Theme style; int leftSplitDip{}, leftSplitGrabY{}, leftSplitStartDip{}; bool leftSplitDragging{};
 Engine eng; LiveQueue nav; Screens screens;
 static constexpr int TRANSITION_CUT=761, TRANSITION_FADE=762, TRANSITION_PICK=763;
 static constexpr const wchar_t* cutLabel=L"Transisi teks: Cut";
 static constexpr const wchar_t* fadeLabel=L"Transisi teks: Fade 350 ms";
 static constexpr UINT_PTR fadeTimer=2;
 transition::SafeTimeline fadeClock;
 transition::PublicTextFade textFade;
 transition::Setting fadeSetting{};
 float liveAlpha=1.f;
 bool fadeTick=false;
 void refreshTextFade(){
  std::optional<transition::LiveKey> key;
  if(eng.live)key=transition::LiveKey{eng.live->id,eng.liveIndex};
  const auto mode=eng.mode==Mode::Normal?transition::Mode::Normal:eng.mode==Mode::Black?
   transition::Mode::Black:eng.mode==Mode::Clear?transition::Mode::Clear:transition::Mode::Logo;
  // Foreground A/V continues to Cut; the existing player combines media/underlay.
  const bool textOnly=eng.live&&eng.live->media.empty()&&eng.liveIndex<eng.live->slides.size()&&
   !eng.live->slides[eng.liveIndex].empty();
  liveAlpha=fadeClock.observe(key,fadeSetting,GetTickCount64(),
     {mode,eng.paused(),eng.pending||!textOnly||fadeSetting.kind==transition::Kind::Cut,!eng.live});
  if(liveAlpha<1.f&&!fadeTick){
   fadeTick=SetTimer(win,fadeTimer,16,nullptr)!=0;
   if(!fadeTick)liveAlpha=1.f;
  }else if(liveAlpha>=1.f&&fadeTick){KillTimer(win,fadeTimer);fadeTick=false;}
 }
 void advanceFade(){
  if(screens.audienceOpen()||eng.pending)screens.refresh(win,eng);
  refreshTextFade();
  InvalidateRect(get(LC),nullptr,FALSE);
 }
 HMENU transitionMenu{};
 void markTransition() const {
  if(auto button=GetDlgItem(win,TRANSITION_PICK)){
   const auto label=fadeSetting.kind==transition::Kind::Fade?L"Transisi: Fade":L"Transisi: Cut";
   wchar_t previous[32]{};GetWindowTextW(button,previous,32);
   if(lstrcmpW(previous,label)!=0){SetWindowTextW(button,label);InvalidateRect(button,nullptr,FALSE);}
  }
  if(!transitionMenu)return;
  CheckMenuItem(transitionMenu,TRANSITION_CUT,MF_BYCOMMAND|(fadeSetting.kind==transition::Kind::Cut?MF_CHECKED:MF_UNCHECKED));
  CheckMenuItem(transitionMenu,TRANSITION_FADE,MF_BYCOMMAND|(fadeSetting.kind==transition::Kind::Fade?MF_CHECKED:MF_UNCHECKED));
 }
 using RemoteTool=remote::Win32RemotePanel<>;
 static constexpr int REMOTE_HP=RemoteTool::action_open_from_main;
 std::unique_ptr<RemoteTool> remoteTool;
 remote_owner::Catalog remotePreviewCatalog;
 bool remotePreviewOwnerReady() const noexcept {
  return win&&GetCurrentThreadId()==GetWindowThreadProcessId(win,nullptr)&&IsWindowEnabled(win);
 }
 std::vector<remote::PreviewEntry> publishRemotePreviewCatalog(){
  remotePreviewCatalog.clear();
  if(!remotePreviewOwnerReady()||!lib)return {};
  const auto labels=remotePreviewCatalog.publish(lib->songs(),lib->backgrounds(),eng,remote_owner::safeLocalImage);
  std::vector<remote::PreviewEntry> wire;
  wire.reserve(labels.size());
  for(const auto& label:labels)wire.push_back({label.kind==remote_owner::Kind::Song?
      remote::PreviewKind::Song:remote::PreviewKind::Background,label.title});
  return wire;
 }
 void invalidateRemotePreviewCatalog() noexcept{
  remotePreviewCatalog.clear();
  try{if(remoteTool)remoteTool->invalidate_preview_catalog();}
  catch(...){remoteTool.reset();}
 }
 bool applyRemotePreview(std::size_t index,remote::PreviewKind kind){
  if(!remotePreviewOwnerReady()||!lib)return false;
  if(kind!=remote::PreviewKind::Song&&kind!=remote::PreviewKind::Background)return false;
  const auto selected=kind==remote::PreviewKind::Song?remote_owner::Kind::Song:remote_owner::Kind::Background;
  if(eng.pending)return false;
  try{
   const auto id=remotePreviewCatalog.localId(index,selected);
   if(!id)return false;
   auto candidate=selected==remote_owner::Kind::Song?lib->songById(*id):lib->backgroundById(*id);
   if(!candidate)return false;
   std::vector<Item> current;
   current.push_back(std::move(*candidate));
   if(!remotePreviewCatalog.apply(index,selected,current,eng,remote_owner::safeLocalImage,
       [this](const Item& item){prepare(item);},
       [this](const std::wstring& path){eng.setPreviewBackground(path);}))return false;
   // Never enter the Live player, sync callbacks, audience route or queue.
   refreshPreviewMedia();
   updateWorkspaceText();
   InvalidateRect(get(PC),nullptr,FALSE);
   const int q=sel(schedule);
  EnableWindow(get(ADD),eng.preview.has_value());
  EnableWindow(get(REMOVE),q>=0&&static_cast<size_t>(q)<queue.size());
  EnableWindow(get(QUEUE_UP),q>0&&static_cast<size_t>(q)<queue.size());
  EnableWindow(get(QUEUE_DOWN),q>=0&&static_cast<size_t>(q+1)<queue.size());
  EnableWindow(get(GO),eng.preview.has_value()&&!eng.pending);
   return true;
  }catch(...){return false;}
 }
 void showRemote(){
  if(!remoteTool)remoteTool=std::make_unique<RemoteTool>(win,eng,remote::enumerate_adapter_candidates,
    remote::encode_remote_qr,[this]{
      SendMessageW(live,LB_SETCURSEL,eng.liveIndex,0);
      refresh();
    },remote::system_fill,[this]{
      screens.refresh(win,eng);
      return !eng.pending;
    },[this]{return publishRemotePreviewCatalog();},
      [this](std::size_t index,remote::PreviewKind kind){return applyRemotePreview(index,kind);});
  if(!remoteTool->show())MessageBoxW(win,L"Jendela Remote HP tidak dapat dibuka.",L"Remote HP",MB_OK|MB_ICONWARNING);
 }
 Player still, playing;
 std::unique_ptr<Library> lib;
 std::vector<Item> catalog,queue,rightCatalog,rightAll;
 bool rightBackground=false; std::uint64_t paintedPreviewToken{},paintedLiveToken{};
 std::wstring ppath,lpath,oldStatus,mediaDetails;
 std::weak_ptr<const void> lastPreviewPng,lastLivePng;
 bool loop=false;
 std::future<ews::Preview> ewsTask;
 std::future<ScheduleFile> scheduleFileTask;
 std::future<void> writeScheduleTask;
 std::filesystem::path savingPath,activeLibraryRoot;
 std::set<std::uint64_t> sessionRelinks;
 std::future<RestoredProfile> restoreTask;
 void restoreLegacyBackup(bool withMedia=false){
  if(restoreTask.valid()){MessageBoxW(win,L"Pemulihan sebelumnya masih berjalan.",L"Pulihkan ke profil baru",MB_OK);return;}
  wchar_t path[4096]{};
  OPENFILENAMEW dlg{};
  dlg.lStructSize=sizeof(dlg);dlg.hwndOwner=win;
  dlg.lpstrFilter=L"Cadangan Worship Deck (*.abbackup)\0*.abbackup\0\0";
  dlg.lpstrFile=path;dlg.nMaxFile=4096;
  dlg.lpstrTitle=L"Pilih cadangan Worship Deck";
  dlg.Flags=OFN_EXPLORER|OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR;
  if(!GetOpenFileNameW(&dlg))return;
  const std::filesystem::path source(path);
  if(CompareStringOrdinal(source.extension().c_str(),-1,L".abbackup",-1,TRUE)!=CSTR_EQUAL){
   MessageBoxW(win,L"Pilih berkas .abbackup.",L"Pulihkan ke profil baru",MB_OK|MB_ICONWARNING);return;
  }
  const auto roaming=std::filesystem::path(env(L"APPDATA"));
  const auto local=std::filesystem::path(env(L"LOCALAPPDATA"));
  const auto overrideRoot=std::filesystem::path(env(L"ABW_DATA_DIR"));
  GUID guid{};wchar_t identifier[40]{};
  if(FAILED(CoCreateGuid(&guid))||StringFromGUID2(guid,identifier,40)!=39||roaming.empty()){
   MessageBoxW(win,L"Lokasi profil baru tidak dapat disiapkan.",L"Pulihkan ke profil baru",MB_OK|MB_ICONWARNING);return;
  }
  const auto profileName=L"Profil-"+std::wstring(identifier+1,36);
  const auto proposed=roaming/L"id.anggurbaru.worshipdeck.restored"/profileName;
  const auto question=L"Sumber:\n"+source.wstring()+L"\n\nProfil baru:\n"+proposed.wstring()+
    (withMedia?L"\n\nMaks. 64 MiB database, 64 MiB aset media (256 file). Latar gambar jadwal harus termasuk dalam cadangan. "
      L"Tidak mencakup audio jadwal, jenis latar lain, file proyek, atau tautan media luar. Cadangan yang tidak didukung ditolak.":
      L"\n\nMaks. 64 MiB database. Hanya cadangan database tanpa media, latar, audio, atau file jadwal terpisah. "
      L"Cadangan yang tidak didukung ditolak.")+
    L"\n\nPustaka aktif, Preview, dan Live tidak berubah. Profil baru tidak dibuka otomatis.\n\nMulai pemulihan?";
  if(MessageBoxW(win,question.c_str(),L"Pulihkan ke profil baru",MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2)!=IDYES)return;
  const auto active=activeLibraryRoot;
  std::packaged_task<RestoredProfile()> task([=]{
   auto protectedRoots=gatherProtectedRestoreRoots(roaming,local,active,overrideRoot);
   return withMedia?restorePackagedMediaIntoAppOwned(source,roaming,profileName,protectedRoots):
       restoreLegacyDatabaseIntoAppOwned(source,roaming,profileName,protectedRoots);
  });
  auto next=task.get_future();std::thread(std::move(task)).detach();restoreTask=std::move(next);
 }
 void pollRestore(){
  if(!IsWindowEnabled(win)||!restoreTask.valid()||
     restoreTask.wait_for(std::chrono::seconds(0))!=std::future_status::ready)return;
  try{
   const auto restored=restoreTask.get();
   const auto outcome=L"Profil baru tersimpan:\n"+restored.profile.wstring()+L"\n\n"+
      std::to_wstring(restored.songs)+L" lagu, "+std::to_wstring(restored.schedules)+L" jadwal, "+std::to_wstring(restored.assets)+L" aset. "+
      (restored.externalMetadataCleared?std::to_wstring(restored.externalMetadataCleared)+L" rujukan luar dibersihkan. ":L"")+
      L"Pustaka aktif tidak berubah.";
   MessageBoxW(win,outcome.c_str(),L"Pulihkan ke profil baru",MB_OK|MB_ICONINFORMATION);
  }catch(const std::exception& error){
   auto len=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,error.what(),-1,nullptr,0);
   std::wstring reason=L"Profil baru tidak dipulihkan. Pustaka aktif tidak diubah.";
   if(len>1&&len<2048){
    std::wstring detail(static_cast<size_t>(len),L'\0');
    if(MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,error.what(),-1,detail.data(),len)){detail.pop_back();reason+=L"\n\n"+detail;}
   }
   MessageBoxW(win,reason.c_str(),L"Pulihkan ke profil baru",MB_OK|MB_ICONWARNING);
  }
 }
 static std::wstring scheduleStamp(){
  SYSTEMTIME t{};GetLocalTime(&t);wchar_t title[100]{};
  swprintf_s(title,L"Jadwal %04u-%02u-%02u %02u.%02u.%02u",t.wYear,t.wMonth,t.wDay,t.wHour,t.wMinute,t.wSecond);
  return title;
 }
 void saveScheduleToFile(){
  if(writeScheduleTask.valid()){MessageBoxW(win,L"File jadwal sebelumnya masih disimpan.",L"Simpan file jadwal",MB_OK);return;}
  if(queue.empty()){MessageBoxW(win,L"Tambahkan bahan ke Jadwal terlebih dahulu.",L"Simpan file jadwal",MB_OK);return;}
  const auto incompatible=std::find_if(queue.begin(),queue.end(),[](const Item& item){
   return !item.background.empty()||(!item.media.empty()&&!item.imageOwner)||(item.media.empty()&&(item.slides.empty()||item.imageOwner));
  });
  if(incompatible!=queue.end()){
   auto reason=L"Ekspor .abw mendukung teks dan PNG bawaan paket, bukan media atau latar lain. Item: "+
     incompatible->title+L".\n\nJadwal tidak diubah."; 
   MessageBoxW(win,reason.c_str(),L"Simpan file jadwal",MB_OK|MB_ICONWARNING);return;
  }
  wchar_t path[4096]{};
  const auto suggestion=scheduleStamp()+L".abw";
  wcscpy_s(path,suggestion.c_str());
  OPENFILENAMEW dlg{};
  dlg.lStructSize=sizeof(dlg);dlg.hwndOwner=win;dlg.lpstrFilter=L"Jadwal Worship Deck (*.abw)\0*.abw\0\0";
  dlg.lpstrFile=path;dlg.nMaxFile=4096;dlg.lpstrDefExt=L"abw";dlg.lpstrTitle=L"Simpan file jadwal Worship Deck";
  dlg.Flags=OFN_EXPLORER|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR;
  if(!GetSaveFileNameW(&dlg)){
   if(CommDlgExtendedError())MessageBoxW(win,L"Dialog Simpan tidak dapat membuka pilihan tersebut.",L"Simpan file jadwal",MB_OK|MB_ICONWARNING);
   return;
  }
  const std::filesystem::path chosen(path);
  if(CompareStringOrdinal(chosen.extension().c_str(),-1,L".abw",-1,TRUE)!=CSTR_EQUAL){
   MessageBoxW(win,L"Gunakan nama file dengan akhiran .abw.",L"Simpan file jadwal",MB_OK|MB_ICONWARNING);return;
  }
  if(GetFileAttributesW(chosen.c_str())!=INVALID_FILE_ATTRIBUTES){
   MessageBoxW(win,L"File itu sudah ada. Pilih nama baru; file lama tidak ditimpa.",L"Simpan file jadwal",MB_OK|MB_ICONWARNING);
   return;
  }
  auto snapshot=queue;
  auto title=chosen.stem().wstring();
  std::packaged_task<void()> write([chosen,title=std::move(title),snapshot=std::move(snapshot)]() mutable{
   saveImageScheduleFile(chosen,prepareOwnedImageSchedule(title,snapshot,{}));
  });
  auto next=write.get_future();std::thread(std::move(write)).detach();
  writeScheduleTask=std::move(next);savingPath=chosen;
 }
 void pollScheduleSave(){
  if(!IsWindowEnabled(win)||!writeScheduleTask.valid()||
     writeScheduleTask.wait_for(std::chrono::seconds(0))!=std::future_status::ready)return;
  try{writeScheduleTask.get();}
  catch(const std::exception& e){
   auto len=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,e.what(),-1,nullptr,0);
   std::wstring reason=L"File jadwal tidak berhasil disimpan.";
   if(len>1&&len<2048){
    std::wstring decoded(static_cast<size_t>(len),L'\0');
    if(MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,e.what(),-1,decoded.data(),len)){decoded.pop_back();reason+=L"\n"+decoded;}
   }
   MessageBoxW(win,reason.c_str(),L"Simpan file jadwal",MB_OK|MB_ICONWARNING);return;
  }
  const auto notice=L"File jadwal tersimpan:\n"+savingPath.wstring()+L"\n\nRiwayat, Preview, dan Live tidak berubah.";
  MessageBoxW(win,notice.c_str(),L"Simpan file jadwal",MB_OK|MB_ICONINFORMATION);
 }
 size_t ewsSequence=0;
 bool ewsReplace=false;
 void openEws(bool replace=false,bool textOnly=false){
  if(ewsTask.valid()||scheduleFileTask.valid()){MessageBoxW(win,L"Jadwal sebelumnya masih dibaca.",L"Impor jadwal",MB_OK);return;}
  wchar_t path[4096]{};
  OPENFILENAMEW dlg{};dlg.lStructSize=sizeof(dlg);dlg.hwndOwner=win;dlg.lpstrFilter=textOnly?L"Jadwal Worship Deck (*.abw)\0*.abw\0\0":replace?
   L"Semua file jadwal (*.abw;*.ews)\0*.abw;*.ews\0Jadwal Worship Deck (*.abw)\0*.abw\0Jadwal EasyWorship (*.ews)\0*.ews\0\0":
   L"Jadwal EasyWorship (*.ews)\0*.ews\0\0";
  dlg.lpstrTitle=textOnly?L"Buka .abw sebagai teks saja":replace?L"Buka file jadwal":L"Impor jadwal EasyWorship";
  dlg.lpstrFile=path;dlg.nMaxFile=4096;dlg.Flags=OFN_EXPLORER|OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR;
  if(!GetOpenFileNameW(&dlg)){
   if(CommDlgExtendedError())MessageBoxW(win,L"Dialog file tidak dapat membuka pilihan tersebut.",L"Buka file jadwal",MB_OK|MB_ICONWARNING);
   return;
  }
  const std::filesystem::path selected(path);
  const auto ext=selected.extension().wstring();
  if(replace&&CompareStringOrdinal(ext.c_str(),-1,L".abw",-1,TRUE)==CSTR_EQUAL){
   const auto cache=activeLibraryRoot;
   std::packaged_task<ScheduleFile()> read([selected,cache,textOnly]{
    if(textOnly)return readScheduleFile(selected);
    return materializeScheduleImages(readImageScheduleFile(selected),cache).schedule;
   });
   auto next=read.get_future();std::thread(std::move(read)).detach();scheduleFileTask=std::move(next);
   return;
  }
  if(textOnly){MessageBoxW(win,L"Pilih berkas jadwal .abw.",L"Buka teks saja",MB_OK);return;}
  if(CompareStringOrdinal(ext.c_str(),-1,L".ews",-1,TRUE)!=CSTR_EQUAL){
   MessageBoxW(win,L"Pilih file jadwal .abw atau .ews.",L"Buka file jadwal",MB_OK|MB_ICONWARNING);return;
  }
  std::packaged_task<ews::Preview()> read([file=std::filesystem::path(path)]{return ews::read(file);});
  auto next=read.get_future();std::thread(std::move(read)).detach();ewsTask=std::move(next);ewsReplace=replace;
 }
 void pollScheduleFile(){
  if(!IsWindowEnabled(win)||!scheduleFileTask.valid()||
     scheduleFileTask.wait_for(std::chrono::seconds(0))!=std::future_status::ready)return;
  ScheduleFile picked;
  try{picked=scheduleFileTask.get();}
  catch(const std::exception& e){
   auto len=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,e.what(),-1,nullptr,0);
   std::wstring message=L"Jadwal tidak dibuka. File .abw harus berisi teks dan/atau PNG bawaan paket. Audio, video, latar, dan tautan luar belum didukung.";
   if(len>1&&len<2048){
    std::wstring decoded(static_cast<size_t>(len),L'\0');
    if(MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,e.what(),-1,decoded.data(),len)){decoded.pop_back();message+=L"\n"+decoded;}
   }
   message+=L"\n\nJadwal, Preview, dan Live tidak berubah.";
   MessageBoxW(win,message.c_str(),L"Buka file jadwal",MB_OK|MB_ICONWARNING);return;
  }
  std::wstring message=L"Jadwal: "+picked.title+L"\nItem yang terbaca: "+std::to_wstring(picked.items.size())+L".";
  const auto limit=std::min<size_t>(8,picked.warnings.size());
  for(size_t i=0;i<limit;++i)message+=L"\n• "+picked.warnings[i].substr(0,250);
  if(picked.warnings.size()>limit)message+=L"\n"+std::to_wstring(picked.warnings.size()-limit)+L" peringatan lain.";
  message+=queue.empty()?L"\n\nBuka sebagai Jadwal kerja? Preview dan Live tetap sama.":L"\n\nGanti Jadwal kerja? Preview dan Live tetap sama.";
  if(MessageBoxW(win,message.c_str(),L"Buka file jadwal",MB_YESNO|MB_DEFBUTTON2|
      (picked.warnings.empty()?MB_ICONQUESTION:MB_ICONWARNING))!=IDYES)return;
  nav.replace(eng,queue,std::move(picked.items));fill(schedule,queue);
  if(!queue.empty())SendMessageW(schedule,LB_SETCURSEL,0,0);
 }
 void pollEws(){
  if(!IsWindowEnabled(win)||!ewsTask.valid()||ewsTask.wait_for(std::chrono::seconds(0))!=std::future_status::ready)return;
  auto parsed=ewsTask.get();
  if(!parsed.error.empty()){MessageBoxW(win,parsed.error.c_str(),L"Jadwal tidak dapat dibaca",MB_OK|MB_ICONWARNING);return;}
  EwsDialog dialog{parsed,font};dialog.replacing=ewsReplace;
  auto chosen=dialog.show(win);
  if(chosen.empty())return;
  std::vector<Item> addition;
  for(auto n:chosen){
   auto& row=parsed.rows[n];
   addition.push_back({L"__ews__"+std::to_wstring(++ewsSequence),std::move(row.title),std::move(row.slides),L"",L"",std::move(row.notes),0,ItemKind::Song});
   addition.back().slideSections=std::move(row.slideSections);
  }
  if(ewsReplace)nav.replace(eng,queue,std::move(addition));
  else{queue.reserve(queue.size()+addition.size());for(auto& item:addition)nav.append(queue,std::move(item));}
  fill(schedule,queue);
  if(!queue.empty())SendMessageW(schedule,LB_SETCURSEL,ewsReplace?0:queue.size()-addition.size(),0);
 }
 int category=SONGS;
 ~App(){if(galleryIcons)ImageList_Destroy(galleryIcons);for(auto f:{font,strong})if(f)DeleteObject(f);if(panel)DeleteObject(panel);}
 void make(const wchar_t* cls,const wchar_t* title,int id,DWORD style=0,DWORD ex=0){
  HWND h=CreateWindowExW(ex,cls,title,WS_CHILD|WS_VISIBLE|style,0,0,0,0,win,
   reinterpret_cast<HMENU>(static_cast<INT_PTR>(id)),GetModuleHandleW(nullptr),nullptr);
  SendMessageW(h,WM_SETFONT,reinterpret_cast<WPARAM>(font),TRUE);
 }
 HWND get(int id){return GetDlgItem(win,id);}
 int sel(HWND h){return static_cast<int>(SendMessageW(h,LB_GETCURSEL,0,0));}
 void fill(HWND h,const std::vector<Item>& items){
  SendMessageW(h,LB_RESETCONTENT,0,0);
  for(const auto& i:items)SendMessageW(h,LB_ADDSTRING,0,reinterpret_cast<LPARAM>(i.title.c_str()));
 }
 void slides(HWND h,const std::optional<Item>& item,size_t selected){
  SendMessageW(h,LB_RESETCONTENT,0,0);
  if(!item)return;
  for(size_t i=0;i<item->slides.size();++i){
   auto s=item->slides[i].substr(0,120);
   for(auto& c:s)if(c==L'\r'||c==L'\n')c=L' ';
   const auto section=operatorSection(item->slideSection(i),item->kind==ItemKind::Song);
   s=(section.empty()?std::to_wstring(i+1):section)+L"  "+s;
   SendMessageW(h,LB_ADDSTRING,0,reinterpret_cast<LPARAM>(s.c_str()));
  }
  if(!item->slides.empty())SendMessageW(h,LB_SETCURSEL,selected,0);
 }

 bool galleryUpdating=false;
 HIMAGELIST galleryIcons{};
 struct GalleryBatch { std::uint64_t serial{}; std::vector<GalleryPoster> posters; };
 std::uint64_t gallerySerial=0;
 int galleryNext=0;
 std::future<GalleryBatch> galleryTask;
 int gallerySelection(){return ListView_GetNextItem(rightList,-1,LVNI_SELECTED);}
 int appendGalleryIcon(const std::vector<BYTE>* pixels,const wchar_t* label,COLORREF color){
  BITMAPINFO bmi{};
  auto& header=bmi.bmiHeader;header.biSize=sizeof(header);header.biWidth=galleryW;
  header.biHeight=-LONG(galleryH);header.biPlanes=1;header.biBitCount=32;header.biCompression=BI_RGB;
  void* data=nullptr;
  HDC dc=CreateCompatibleDC(nullptr);
  if(!dc)return -1;
  HBITMAP bitmap=CreateDIBSection(dc,&bmi,DIB_RGB_COLORS,&data,nullptr,0);
  if(!bitmap||!data){if(bitmap)DeleteObject(bitmap);DeleteDC(dc);return -1;}
  if(pixels)std::copy(pixels->begin(),pixels->end(),static_cast<BYTE*>(data));
  else{
   const auto old=SelectObject(dc,bitmap);
   const auto prior=SelectObject(dc,font);
   RECT rect{0,0,LONG(galleryW),LONG(galleryH)};
   operator_theme::fill(dc,rect,color);
   SetBkMode(dc,TRANSPARENT);SetTextColor(dc,RGB(255,255,255));
   DrawTextW(dc,label,-1,&rect,DT_SINGLELINE|DT_VCENTER|DT_CENTER|DT_NOPREFIX);
   GdiFlush();
   auto* bits=static_cast<BYTE*>(data);
   for(UINT i=3;i<galleryW*galleryH*4;i+=4)bits[i]=255;
   SelectObject(dc,prior);SelectObject(dc,old);
  }
  const int index=ImageList_Add(galleryIcons,bitmap,nullptr);
  DeleteObject(bitmap);DeleteDC(dc);return index;
 }
 void reloadGallery(){
  ++gallerySerial;galleryNext=0;galleryUpdating=true;
  ListView_DeleteAllItems(rightList);
  if(galleryIcons){
   ImageList_RemoveAll(galleryIcons);
   appendGalleryIcon(nullptr,L"GAMBAR",RGB(73,59,92));
   appendGalleryIcon(nullptr,L"VIDEO",RGB(35,59,72));
   appendGalleryIcon(nullptr,L"AUDIO",RGB(56,61,77));
   appendGalleryIcon(nullptr,L"MEDIA",RGB(64,64,71));
  }
  for(int row=0;row<static_cast<int>(rightCatalog.size());++row){
   const auto& entry=rightCatalog[row];
   const auto& path=rightBackground?entry.background:entry.media;
   const auto kind=relink::kind(path);
   LVITEMW item{};item.mask=LVIF_TEXT|LVIF_IMAGE;item.iItem=row;
   item.pszText=const_cast<wchar_t*>(entry.title.c_str());
   item.iImage=imageMediaPath(path)?0:kind==relink::Kind::Video?1:kind==relink::Kind::Audio?2:3;
   ListView_InsertItem(rightList,&item);
  }
  galleryUpdating=false;
 }
 void pollGallery(){
  if(galleryTask.valid()){
   if(galleryTask.wait_for(std::chrono::seconds(0))!=std::future_status::ready)return;
   const auto result=galleryTask.get();
   if(result.serial==gallerySerial&&galleryIcons){
    for(const auto& poster:result.posters){
     if(poster.pixels.empty()||poster.row<0||poster.row>=static_cast<int>(rightCatalog.size()))continue;
     LVITEMW item{};item.mask=LVIF_IMAGE;item.iItem=poster.row;
     item.iImage=appendGalleryIcon(&poster.pixels,L"",0);
     if(item.iImage>=0)ListView_SetItem(rightList,&item);
    }
   }
  }
  if(!galleryIcons||!IsWindowVisible(win))return;
  const auto limit=std::min(48,static_cast<int>(rightCatalog.size()));
  std::vector<std::pair<int,std::wstring>> batch;
  while(galleryNext<limit&&batch.size()<4){
   const int n=galleryNext++;
   const auto& path=rightBackground?rightCatalog[n].background:rightCatalog[n].media;
   if(imageMediaPath(path))batch.emplace_back(n,path);
  }
  if(!batch.empty()){
   const auto serial=gallerySerial;
   galleryTask=std::async(std::launch::async,[batch=std::move(batch),serial]{
    GalleryBatch result{serial,{}};
    if(SUCCEEDED(CoInitializeEx(nullptr,COINIT_MULTITHREADED))){
     struct ComRelease {~ComRelease(){CoUninitialize();}} release;
     for(const auto& entry:batch)result.posters.push_back(decodeGalleryPoster(entry.first,entry.second));
    }
    return result;
   });
  }
 }
 void filterRight(){
  wchar_t text[256]{};GetWindowTextW(get(RIGHT_FILTER),text,256);
  std::wstring pattern(text);
  for(auto& c:pattern)c=static_cast<wchar_t>(towlower(c));
  rightCatalog.clear();
  for(const auto& item:rightAll){
   auto name=item.title;for(auto& c:name)c=static_cast<wchar_t>(towlower(c));
   if(pattern.empty()||name.find(pattern)!=std::wstring::npos)rightCatalog.push_back(item);
  }
  reloadGallery();
  EnableWindow(get(RIGHT_PREPARE),FALSE);
 }
 void rightRefresh(){
  rightAll=rightBackground?lib->backgrounds():lib->media();
  filterRight();
  SetWindowTextW(get(RIGHT_PREPARE),rightBackground?L"Ke Preview":L"Pratinjau");
  EnableWindow(get(RIGHT_PREPARE),FALSE);
  EnableWindow(get(RIGHT_IMPORT),TRUE);
  InvalidateRect(get(MEDIA),nullptr,TRUE);InvalidateRect(get(RIGHT_BACKGROUND),nullptr,TRUE);
 }
 void cat(){
  wchar_t text[512]{};GetWindowTextW(query,text,512);
  if(category==BIBLE)catalog=*text?lib->verses(text):std::vector<Item>{};
  else if(category==LOAD)catalog=lib->schedules();
  else catalog=lib->songs();
  if(category!=BIBLE&&*text){
   auto fold=[](std::wstring v){for(auto& ch:v)ch=static_cast<wchar_t>(towlower(ch));return v;};
   const auto pattern=fold(text);
   catalog.erase(std::remove_if(catalog.begin(),catalog.end(),[&](const Item& item){
    return fold(item.title).find(pattern)==std::wstring::npos;
   }),catalog.end());
  }
  const auto label=category==BIBLE?L"Cari ayat":category==LOAD?L"Cari jadwal":L"Cari lagu";
  const auto placeholder=category==BIBLE?L"Rujukan atau kata kunci":category==LOAD?L"Judul jadwal":L"Judul lagu";
  SetWindowTextW(get(FIND),label);
  SendMessageW(query,0x1501,TRUE,reinterpret_cast<LPARAM>(placeholder));
  fill(resource,catalog);
 }
 void switchCatalog(int next){
  if(category!=next){category=next;SetWindowTextW(query,L"");}
  cat();
  InvalidateRect(get(SONGS),nullptr,TRUE);InvalidateRect(get(BIBLE),nullptr,TRUE);
 }
 void prepare(const Item& item){eng.prepare(item);slides(preview,eng.preview,0);}
 static bool imageMediaPath(const std::wstring& path){
  const wchar_t* ext=wcsrchr(path.c_str(),L'.');
  return ext&&(!_wcsicmp(ext,L".png")||!_wcsicmp(ext,L".jpg")||!_wcsicmp(ext,L".jpeg")||
         !_wcsicmp(ext,L".bmp")||!_wcsicmp(ext,L".gif"));
 }
 void updateWorkspaceText(){
  auto text=[&](int id,const std::wstring& v){wchar_t old[1024]{};GetWindowTextW(get(id),old,1024);if(v!=old)SetWindowTextW(get(id),v.c_str());};
  text(255,(eng.preview?eng.preview->title:L"Belum ada Preview")+
   (eng.preview&&!eng.preview->slides.empty()?L"  ·  "+std::to_wstring(eng.previewIndex+1)+L" / "+std::to_wstring(eng.preview->slides.size()):L""));
  text(256,eng.live?eng.live->title:L"Belum ada item Live");
  text(257,eng.pending?L"AUDIENS TERTAHAN":screens.audienceOpen()&&eng.live?L"ON AIR":eng.live?L"SIARAN LOKAL":L"SIAP");
  text(258,L"Buka jadwal atau tambah dari Preview.");
  text(259,category==LOAD?L"Belum ada riwayat jadwal.":category==BIBLE?L"Cari ayat atau kata kunci.":L"Belum ada lagu. Pilih + Lagu.");
  const auto cardHint=[](const std::optional<Item>& item,const Player& player,bool preview)->const wchar_t*{
   if(!item)return preview?L"Pilih item untuk Preview.":L"";
   if(item->media.empty())return L"Item ini tidak memiliki slide.";
   if(FAILED(player.error()))return preview?L"Preview media gagal. Lihat Alat > Status media.":L"Media Live gagal. Lihat Alat > Status media.";
   if(!player.ready())return preview?L"Menyiapkan Preview media...":L"Menyiapkan media Live...";
   if(item->imageOwner||imageMediaPath(item->media))return preview?L"Gambar siap dipratinjau.":L"Gambar siap di Live.";
   return L"Media tidak memiliki slide.";
  };
  text(260,cardHint(eng.preview,still,true));
  text(262,cardHint(eng.live,playing,false));
  text(261,rightBackground?L"Belum ada latar. Pilih Impor.":L"Belum ada media. Pilih Impor.");
  if(!IsWindowVisible(win))return;
  const auto visible=[](HWND h,bool show){if(static_cast<bool>(IsWindowVisible(h))!=show)ShowWindow(h,show?SW_SHOWNA:SW_HIDE);};
  const auto empty=[&](HWND list,int label,bool missing){visible(list,!missing);visible(get(label),missing);};
  empty(schedule,258,queue.empty());empty(resource,259,catalog.empty());
  empty(preview,260,!eng.preview||eng.preview->slides.empty());empty(rightList,261,rightCatalog.empty());
  visible(live,eng.live&&!eng.live->slides.empty());
  visible(get(262),eng.live&&eng.live->slides.empty());
 }
 void refreshPreviewMedia(){
  const auto previewToken=eng.preview?eng.preview->queueToken:0;
  if(paintedPreviewToken!=previewToken){
   paintedPreviewToken=previewToken;InvalidateRect(schedule,nullptr,FALSE);
  }
  auto p=eng.preview&&!eng.preview->media.empty()?eng.preview->media:eng.previewBackground();
  std::shared_ptr<const void> previewPng;
  if(eng.preview&&!eng.preview->media.empty()&&p==eng.preview->media)previewPng=eng.preview->imageOwner;
  if(p!=ppath||previewPng!=lastPreviewPng.lock()){
   ppath=p;lastPreviewPng=previewPng;
   if(p.empty())still.stop();else still.preview(p,std::move(previewPng));
  }
 }
 void refresh(){
  refreshPreviewMedia();
  const auto liveToken=eng.live?eng.live->queueToken:0;
  if(paintedLiveToken!=liveToken){
   paintedLiveToken=liveToken;InvalidateRect(schedule,nullptr,FALSE);
  }
  auto l=eng.live?(eng.live->media.empty()?eng.background():eng.live->media):L"";
  bool loopNew=eng.live&&eng.live->media.empty();
  std::shared_ptr<const void> livePng;
  if(eng.live&&!eng.live->media.empty()&&l==eng.live->media)livePng=eng.live->imageOwner;
  if(l!=lpath||loopNew!=loop||livePng!=lastLivePng.lock()){
   lpath=l;loop=loopNew;lastLivePng=livePng;
   if(l.empty())playing.stop();else playing.play(l,loop,std::move(livePng));
  }
  playing.pause(eng.paused());
  screens.refresh(win,eng);
  updateWorkspaceText();
  if(remoteTool&&eng.pending)remoteTool->sync();
  refreshTextFade();
  InvalidateRect(get(PC),nullptr,FALSE);InvalidateRect(get(LC),nullptr,FALSE);
  std::wstring s=screens.audienceOpen()?L"Audiens aktif":L"Audiens mati";
  s+=screens.stageOpen()?L"  |  Panggung aktif":L"  |  Panggung mati";
  if(ewsTask.valid())s+=L"  |  Membaca jadwal EasyWorship...";
  else if(scheduleFileTask.valid())s+=L"  |  Membaca file jadwal...";
  if(writeScheduleTask.valid())s+=L"  |  Menyimpan file jadwal...";
  if(eng.pending)s+=L"  |  Audiens terlepas; pilih ulang layarnya.";
  else if(eng.live)s+=L"  |  Live: "+eng.live->title;
  else s+=L"  |  Belum Live";
  const HRESULT liveError=playing.error(), previewError=still.error();
  mediaDetails.clear();
  if(!lpath.empty()&&FAILED(liveError)){
   s+=L"  |  Media Live gagal (Alat > Status media)";
   mediaDetails=mediaReport(L"Live",lpath,liveError);
  }else if(!lpath.empty()&&!loop&&playing.finished()&&
           !(playing.ready()&&(imageMediaPath(lpath)||(eng.live&&eng.live->imageOwner&&lpath==eng.live->media)))){
   s+=L"  |  Media Live selesai";
   mediaDetails=L"Media Live selesai. Frame terakhir tetap tampil. Tekan Go Live untuk memutar ulang dari Preview.";
  }
  if(!ppath.empty()&&FAILED(previewError)){
   s+=L"  |  Preview media gagal";
   if(!mediaDetails.empty())mediaDetails+=L"\n\n";
   mediaDetails+=mediaReport(L"Preview",ppath,previewError);
  }
  if(s!=oldStatus){oldStatus=s;SetWindowTextW(status,s.c_str());}
  EnableWindow(get(GO),eng.preview.has_value()&&!eng.pending);
  EnableWindow(get(LIVE_ITEM_PREV),nav.availability(eng,queue,LiveItemStep::Previous)==LiveQueueResult::Changed);
  EnableWindow(get(LIVE_ITEM_NEXT),nav.availability(eng,queue,LiveItemStep::Next)==LiveQueueResult::Changed);
  for(int n:{STOP,BEFORE,NEXT,BLACK,CLEAR,LOGO})EnableWindow(get(n),eng.live.has_value());
 }
 static std::wstring mediaReport(const wchar_t* title,const std::wstring& path,HRESULT result){
  wchar_t code[32]{};swprintf_s(code,L"0x%08lX",static_cast<unsigned long>(result));
  if(result==HRESULT_FROM_WIN32(ERROR_MOD_NOT_FOUND)||result==HRESULT_FROM_WIN32(ERROR_PROC_NOT_FOUND)){
   return std::wstring(title)+L": Audio/video belum bisa diputar karena komponen media Windows tidak tersedia ("+code+L").\n"
    L"PNG/JPEG tetap dapat digunakan. Di Windows 7 SP1 edisi N/KN, cek Media Feature Pack resmi sesuai arsitektur Windows. "
    L"Gunakan pembaruan resmi Microsoft, jangan unduh DLL satuan.";
  }
  return std::wstring(title)+L": "+std::filesystem::path(path).filename().wstring()+L" ("+code+L").\n"
    L"Periksa apakah berkas masih dapat dibuka. Jika bisa, coba impor salinan PNG/JPEG atau MP4 H.264/AAC. "
    L"Untuk Live, gunakan Stop (F6) sebelum mengganti item bila perlu.";
 }
 void checkSchedule(){
  const auto existing=screen_detail::displays();
  RECT desk{};GetWindowRect(win,&desk);
  bool separate=false;
  for(const auto& display:existing)
   if(screen_detail::safe(existing,display,desk,nullptr,true))separate=true;
  std::wstring report=L"Item jadwal: "+std::to_wstring(queue.size())+L".\n";
  report+=eng.pending?L"Audiens tertahan. Konfirmasi layar tujuan melalui Audiens (F7).\n":
   screens.audienceOpen()?L"Audiens aktif.\n":
   separate?L"Audiens belum dibuka. Ada layar terpisah; periksa apakah sudah dipakai Panggung.\n":
    L"Audiens belum dibuka. Tidak ada layar terpisah; pilih Perluas di Windows.\n";
  report+=screens.stageOpen()?L"Panggung aktif.\n":L"Panggung belum dibuka.\n";
  size_t problems=0;
  auto check=[&](const std::wstring& title,const wchar_t* type,const std::wstring& location){
   if(location.empty())return;
   bool missing=false,unverified=false;
   try{
    std::filesystem::path path(location);
    // Do not touch UNC or mapped network shares from the operator thread.
    auto root=path.root_path().wstring();
    unverified=root.empty()||GetDriveTypeW(root.c_str())!=DRIVE_FIXED;
    if(!unverified){std::error_code err;missing=!std::filesystem::is_regular_file(path,err);}
   }catch(...){unverified=true;}
   if(!missing&&!unverified)return;
   if(++problems>10)return;
   report+=L"\n"+title+L": "+type+(missing?L" tidak ditemukan.":L" perlu dicek manual (lokasi non-lokal atau relatif).");
  };
  for(const auto& item:queue){check(item.title,L"media",item.media);check(item.title,L"latar",item.background);}
  if(problems>10) report+=L"\n"+std::to_wstring(problems-10)+L" temuan lain.";
  if(!problems)report+=L"\nTidak ada rujukan berkas yang terdeteksi hilang.";
  report+=L"\n\nTidak mengubah jadwal atau Live.";
  MessageBoxW(win,report.c_str(),L"Periksa Jadwal",MB_OK|(problems?MB_ICONWARNING:MB_ICONINFORMATION));
 }
 struct SongDraft { Item item; size_t slot=0; };
 static INT_PTR CALLBACK editSongDialog(HWND dlg,UINT message,WPARAM p,LPARAM l){
  auto* st=reinterpret_cast<SongDraft*>(GetWindowLongPtrW(dlg,DWLP_USER));
  auto read=[&](int id){
   auto h=GetDlgItem(dlg,id);int n=GetWindowTextLengthW(h);
   std::wstring v(static_cast<size_t>(n)+1,L'\0');GetWindowTextW(h,v.data(),n+1);v.resize(n);return v;
  };
  auto normalize=[](std::wstring v){
   size_t n=0;while((n=v.find(L"\r\n",n))!=std::wstring::npos)v.erase(n,1);return v;
  };
  auto show=[&]{
   std::wstring formatted;
   for(auto ch:normalize(st->item.slides.at(st->slot))){if(ch==L'\n')formatted+=L'\r';formatted+=ch;}
   SetDlgItemTextW(dlg,103,formatted.c_str());
  };
  auto cache=[&]{
   auto v=normalize(read(103));auto& slide=st->item.slides.at(st->slot);
   if(v!=normalize(slide))slide=std::move(v);
  };
  try{
   if(message==WM_INITDIALOG){
    st=reinterpret_cast<SongDraft*>(l);SetWindowLongPtrW(dlg,DWLP_USER,l);
    SendDlgItemMessageW(dlg,101,EM_SETLIMITTEXT,65535,0);SendDlgItemMessageW(dlg,103,EM_SETLIMITTEXT,1048576,0);
    SetDlgItemTextW(dlg,101,st->item.title.c_str());
    for(size_t i=0;i<st->item.slides.size();++i){
     auto text=operatorSection(st->item.slideSection(i));
     if(text.empty())text=L"Slide "+std::to_wstring(i+1);
     SendDlgItemMessageW(dlg,104,CB_ADDSTRING,0,reinterpret_cast<LPARAM>(text.c_str()));
    }
    SendDlgItemMessageW(dlg,104,CB_SETCURSEL,0,0);show();return TRUE;
   }
   if(!st||message!=WM_COMMAND)return FALSE;
   if(LOWORD(p)==IDCANCEL){EndDialog(dlg,IDCANCEL);return TRUE;}
   if(LOWORD(p)==104&&HIWORD(p)==CBN_SELCHANGE){
    auto n=SendDlgItemMessageW(dlg,104,CB_GETCURSEL,0,0);
    if(n!=CB_ERR&&static_cast<size_t>(n)<st->item.slides.size()){cache();st->slot=static_cast<size_t>(n);show();}
    return TRUE;
   }
   if(LOWORD(p)==IDOK){
    cache();auto title=read(101);
    const auto blank=[](const std::wstring& v){return v.find_first_not_of(L" \r\n\t")==std::wstring::npos;};
    if(blank(title)||std::any_of(st->item.slides.begin(),st->item.slides.end(),blank)){
     MessageBoxW(dlg,L"Judul dan isi tiap slide wajib terisi.",L"Edit lagu",MB_OK);return TRUE;}
    st->item.title=std::move(title);EndDialog(dlg,IDOK);return TRUE;
   }
  }catch(...){EndDialog(dlg,IDCANCEL);return TRUE;}
  return FALSE;
 }
 void editSelectedSong(){
  int r=sel(resource);
  if(category!=SONGS||r<0||static_cast<size_t>(r)>=catalog.size()){
   MessageBoxW(win,L"Pilih lagu dari Pustaka Lagu dulu.",L"Edit lagu",MB_OK);return;}
  const Item before=catalog[static_cast<size_t>(r)];
  if(before.slides.empty()||before.title.size()>65535||std::any_of(before.slides.begin(),before.slides.end(),
    [](const std::wstring& v){return v.size()>524288;})){
   MessageBoxW(win,L"Lagu ini tidak memiliki slide yang dapat diedit.",L"Edit lagu",MB_OK);return;}
  SongDraft draft{before};
  if(DialogBoxParamW(GetModuleHandleW(nullptr),MAKEINTRESOURCEW(11),win,editSongDialog,reinterpret_cast<LPARAM>(&draft))!=IDOK)return;
  if(before.title==draft.item.title&&before.slides==draft.item.slides)return;
  try{lib->editSongText(before,draft.item);invalidateRemotePreviewCatalog();}
  catch(...){MessageBoxW(win,L"Perubahan belum disimpan. Pilih ulang lagu dari Pustaka dan coba lagi.",L"Edit lagu",MB_OK|MB_ICONWARNING);}
  cat();for(size_t i=0;i<catalog.size();++i)if(catalog[i].id==before.id){SendMessageW(resource,LB_SETCURSEL,i,0);break;}
 }
 static INT_PTR CALLBACK songDialog(HWND dlg,UINT message,WPARAM p,LPARAM l){
  if(message==WM_INITDIALOG){SetWindowLongPtrW(dlg,DWLP_USER,l);return TRUE;}
  if(message!=WM_COMMAND)return FALSE;
  if(LOWORD(p)==IDCANCEL){EndDialog(dlg,IDCANCEL);return TRUE;}
  if(LOWORD(p)!=IDOK)return FALSE;
  auto read=[&](int id){
   auto h=GetDlgItem(dlg,id);int n=GetWindowTextLengthW(h);
   std::wstring v(static_cast<size_t>(n)+1,L'\0');GetWindowTextW(h,v.data(),n+1);v.resize(n);return v;};
  auto* item=reinterpret_cast<Item*>(GetWindowLongPtrW(dlg,DWLP_USER));
  try{
   item->title=read(101);item->slides=abw::splitSlides(read(103));
   if(item->title.find_first_not_of(L" \t")==std::wstring::npos||item->slides.empty()){
    MessageBoxW(dlg,L"Isi judul dan lirik terlebih dahulu.",L"Lagu baru",MB_OK|MB_ICONINFORMATION);return TRUE;}
   EndDialog(dlg,IDOK);
  }catch(...){EndDialog(dlg,IDCANCEL);}
  return TRUE;
 }
 void import(int action){
  const bool bible=action==IMPORT_BIBLE, visual=action==IMPORT_MEDIA||action==BACKGROUND||action==RIGHT_IMPORT;
  wchar_t path[4096]{};
  OPENFILENAMEW dialog{};
  dialog.lStructSize=sizeof(dialog);dialog.hwndOwner=win;
  dialog.lpstrFilter=bible?L"Paket Alkitab (*.json)\0*.json\0\0":visual?
   L"Gambar dan video\0*.png;*.jpg;*.jpeg;*.bmp;*.mp4;*.wmv;*.mov;*.m4v;*.avi\0\0":L"Lagu teks UTF-8 (*.txt)\0*.txt\0\0";
  dialog.lpstrFile=path;dialog.nMaxFile=4096;dialog.Flags=OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR;
  dialog.lpstrTitle=bible?L"Impor paket Alkitab berlisensi":visual?L"Pilih gambar atau video":L"Impor lagu: judul dari nama berkas, pisahkan slide dengan baris kosong";
  if(!GetOpenFileNameW(&dialog))return;
  if(visual){
   if(action==BACKGROUND){if(eng.preview)eng.setPreviewBackground(path);}
   else if(action==RIGHT_IMPORT){lib->importMedia(path,true);invalidateRemotePreviewCatalog();rightRefresh();}
   else{auto item=lib->importMedia(path,false);rightBackground=false;rightRefresh();prepare(item);}
   return;
  }
  if(bible){lib->importBible(path);category=BIBLE;}
  else{
   size_t bytes=static_cast<size_t>(std::filesystem::file_size(path));
   if(bytes==0||bytes>1024*1024)throw std::runtime_error("Ukuran berkas");
   std::ifstream file(std::filesystem::path(path),std::ios::binary);
   std::string raw(bytes,'\0');
   if(!file.read(raw.data(),bytes))throw std::runtime_error("Baca berkas");
   if(raw.compare(0,3,"\xef\xbb\xbf")==0)raw.erase(0,3);
   int n=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,raw.data(),static_cast<int>(raw.size()),nullptr,0);
   if(n<=0)throw std::runtime_error("UTF-8");
   std::wstring content(n,L'\0');
   MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,raw.data(),static_cast<int>(raw.size()),content.data(),n);
   if(content.find(L'\0')!=std::wstring::npos)throw std::runtime_error("NUL");
   lib->addSong({L"",std::filesystem::path(path).stem().wstring(),abw::splitSlides(content)});
   invalidateRemotePreviewCatalog();category=SONGS;
  }
  cat();MessageBoxW(win,L"Impor selesai.",L"Pustaka",MB_OK);
 }
 std::vector<std::filesystem::path> relinkProtectedRoots()const{
  std::vector<std::filesystem::path> protectedRoots{activeLibraryRoot};
  for(const auto* variable:{L"APPDATA",L"LOCALAPPDATA"}){
   const std::filesystem::path base(env(variable));
   if(!base.is_absolute())continue;
   for(const auto* profile:{L"id.anggurbaru.worshipdeck",L"id.anggurbaru.worshipdeck.cpp",L"id.anggurbaru.worshipdeck.restored"})
    protectedRoots.push_back(base/profile);
  }
  return protectedRoots;
 }
 void openRelink(int selected,relink::Field field){
  if(selected<0||static_cast<size_t>(selected)>=queue.size())return;
  const wchar_t* caption=field==relink::Field::Media?L"Cari pengganti media":L"Cari pengganti latar";
  auto notify=[&](const wchar_t* words,UINT icon){MessageBoxW(win,words,caption,MB_OK|icon);};
  const auto protectedRoots=relinkProtectedRoots();
  const auto start=queue[selected].queueToken;
  const auto original=relink::path(queue[selected],field);
  const auto type=relink::eligible(queue[selected],field,protectedRoots);
  if(type==relink::Kind::Unknown){
   notify(L"Hanya tautan lokal yang hilang di jadwal kerja yang bisa diganti. Aset paket dan folder aplikasi tidak diubah.",MB_ICONINFORMATION);
   return;
  }
  wchar_t chosen[4096]{};
  OPENFILENAMEW dlg{};dlg.lStructSize=sizeof(dlg);dlg.hwndOwner=win;
  dlg.lpstrFilter=type==relink::Kind::Image?L"Gambar (*.png;*.jpg;*.jpeg;*.bmp;*.webp)\0*.png;*.jpg;*.jpeg;*.bmp;*.webp\0\0":
    type==relink::Kind::Audio?L"Audio (*.mp3;*.wav)\0*.mp3;*.wav\0\0":L"Video (*.mp4)\0*.mp4\0\0";
  dlg.nFilterIndex=1;dlg.lpstrFile=chosen;dlg.nMaxFile=static_cast<DWORD>(std::size(chosen));
  dlg.lpstrTitle=caption;dlg.Flags=OFN_EXPLORER|OFN_NOCHANGEDIR|OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NODEREFERENCELINKS|OFN_NONETWORKBUTTON;
  if(!GetOpenFileNameW(&dlg)){
   if(CommDlgExtendedError())notify(L"Pemilih berkas gagal dibuka. Jadwal tidak berubah.",MB_ICONWARNING);
   return;
  }
  auto row=std::find_if(queue.begin(),queue.end(),[start](const Item& item){return item.queueToken==start;});
  if(row==queue.end()||relink::path(*row,field)!=original){
   notify(L"Item jadwal sudah berubah. Pilih lagi itemnya.",MB_ICONWARNING);return;
  }
  if(relink::kind(chosen)!=type){
   notify(L"Jenis pengganti harus sama: gambar, video, atau audio. Jadwal tidak berubah.",MB_ICONWARNING);return;
  }
  if(!relink::apply(*row,field,original,chosen,protectedRoots)){
   notify(L"Berkas pengganti tidak dapat dibaca sebagai file lokal di luar folder aplikasi, atau tautan awal sudah berubah. Jadwal tidak berubah.",MB_ICONWARNING);
   return;
  }
  sessionRelinks.insert(start);
  notify(L"Tautan diganti untuk sesi ini. Pilih ulang item untuk memeriksa Preview baru. Preview lama dan Live saat ini tetap.\n\nTautan pengganti ini belum bisa disimpan ke riwayat.",MB_ICONINFORMATION);
 }
 void configureQueueMenu(HMENU menu){
  int selected=sel(schedule);
  bool valid=selected>=0&&static_cast<size_t>(selected)<queue.size();
  auto enable=[&](int id,bool state){EnableMenuItem(menu,id,MF_BYCOMMAND|(state?MF_ENABLED:MF_GRAYED));};
  enable(QUEUE_UP,valid&&selected>0);
  enable(QUEUE_DOWN,valid&&static_cast<size_t>(selected+1)<queue.size());
  enable(QUEUE_DUPLICATE,valid);
  enable(QUEUE_PREPARE,valid);
  const auto forbidden=relinkProtectedRoots();
  enable(RELINK_MEDIA,valid&&relink::eligible(queue[selected],relink::Field::Media,forbidden)!=relink::Kind::Unknown);
  enable(RELINK_BACKGROUND,valid&&relink::eligible(queue[selected],relink::Field::Background,forbidden)!=relink::Kind::Unknown);
 }
 void showQueueMenu(POINT point){
  if(point.x==-1&&point.y==-1){
   RECT item{};int q=sel(schedule);
   if(q>=0&&SendMessageW(schedule,LB_GETITEMRECT,q,reinterpret_cast<LPARAM>(&item))!=LB_ERR){
    point={item.left+8,item.bottom};ClientToScreen(schedule,&point);
   }else{point={8,8};ClientToScreen(schedule,&point);}
  }else{
   POINT relative=point;ScreenToClient(schedule,&relative);
   const LRESULT hit=SendMessageW(schedule,LB_ITEMFROMPOINT,0,MAKELPARAM(relative.x,relative.y));
   RECT item{};
   if(HIWORD(hit)||SendMessageW(schedule,LB_GETITEMRECT,LOWORD(hit),reinterpret_cast<LPARAM>(&item))==LB_ERR||
      !PtInRect(&item,relative))return;
   SetFocus(schedule);
   // Programmatic selection does not run Preview on a right-click.
   SendMessageW(schedule,LB_SETCURSEL,LOWORD(hit),0);
  }
  HMENU menu=CreatePopupMenu();if(!menu)return;
  AppendMenuW(menu,MF_STRING,QUEUE_PREPARE,L"Siapkan item ke Preview");
  AppendMenuW(menu,MF_SEPARATOR,0,nullptr);
  AppendMenuW(menu,MF_STRING,QUEUE_UP,L"Geser ke atas");
  AppendMenuW(menu,MF_STRING,QUEUE_DOWN,L"Geser ke bawah");
  AppendMenuW(menu,MF_STRING,QUEUE_DUPLICATE,L"Duplikat item");
  AppendMenuW(menu,MF_SEPARATOR,0,nullptr);
  AppendMenuW(menu,MF_STRING,RELINK_MEDIA,L"Cari pengganti media...");
  AppendMenuW(menu,MF_STRING,RELINK_BACKGROUND,L"Cari pengganti latar...");
  configureQueueMenu(menu);
  auto action=TrackPopupMenu(menu,TPM_RETURNCMD|TPM_NONOTIFY,point.x,point.y,0,win,nullptr);
  DestroyMenu(menu);
  if(action)command(action,0);
 }
 int chooseScheduleAction(bool saving=false){
  HMENU menu=CreatePopupMenu();if(!menu)return 0;
  if(saving){
   AppendMenuW(menu,MF_STRING,SAVE_SCHEDULE_FILE,L"Simpan sebagai file...");
   AppendMenuW(menu,MF_STRING,SAVE_HISTORY,L"Simpan ke riwayat");
  }else{
   AppendMenuW(menu,MF_STRING,OPEN_SCHEDULE_FILE,L"Cari file jadwal...");
   AppendMenuW(menu,MF_STRING,LOAD_HISTORY,L"Buka dari riwayat");
  }
  RECT r{};GetWindowRect(get(saving?SAVE:LOAD),&r);
  const auto id=TrackPopupMenu(menu,TPM_RETURNCMD|TPM_NONOTIFY,r.left,r.bottom,0,win,nullptr);
  DestroyMenu(menu);return id;
 }
 int chooseTransition() const {
  HMENU menu=CreatePopupMenu();if(!menu)return 0;
  RECT r{};
  if(!GetWindowRect(GetDlgItem(win,TRANSITION_PICK),&r)||
     !AppendMenuW(menu,MF_STRING,TRANSITION_CUT,cutLabel)||
     !AppendMenuW(menu,MF_STRING,TRANSITION_FADE,fadeLabel)){
   DestroyMenu(menu);return 0;
  }
  CheckMenuRadioItem(menu,TRANSITION_CUT,TRANSITION_FADE,
     fadeSetting.kind==transition::Kind::Fade?TRANSITION_FADE:TRANSITION_CUT,MF_BYCOMMAND);
  const auto id=TrackPopupMenu(menu,TPM_RETURNCMD|TPM_NONOTIFY,r.left,r.bottom,0,win,nullptr);
  DestroyMenu(menu);return id;
 }
 void command(int id,int event){
  if(id==TRANSITION_PICK){id=chooseTransition();if(!id)return;}
  if(id==TRANSITION_CUT||id==TRANSITION_FADE){
   const auto kind=id==TRANSITION_FADE?transition::Kind::Fade:transition::Kind::Cut;
   if(kind!=fadeSetting.kind&&!transition::saveSetting(activeLibraryRoot,kind)){
    MessageBoxW(win,L"Pilihan transisi tidak tersimpan. Pilihan sebelumnya tetap dipakai.",L"Worship Deck",MB_OK|MB_ICONWARNING);return;
   }
   fadeSetting=id==TRANSITION_FADE?transition::Setting{transition::Kind::Fade,350}:transition::Setting{};
   markTransition();if(id==TRANSITION_CUT)advanceFade();return;
  }
  if(id==LOAD||id==SAVE)id=chooseScheduleAction(id==SAVE);
  if(id==SAVE_SCHEDULE_FILE){saveScheduleToFile();return;}
  if(id==SAVE_HISTORY&&queue.empty()){MessageBoxW(win,L"Tambahkan bahan ke Jadwal terlebih dahulu.",L"Simpan ke riwayat",MB_OK);return;}
  if(id==OPEN_SCHEDULE_FILE||id==OPEN_TEXT_SCHEDULE_FILE){openEws(true,id==OPEN_TEXT_SCHEDULE_FILE);return;}
  if(id==LOAD_HISTORY){switchCatalog(LOAD);refresh();return;}
  if(id==IMPORT_EWS){openEws();return;}
  if(id==RIGHT_FILTER&&event==EN_CHANGE){filterRight();return;}
  if(id==MEDIA||id==RIGHT_BACKGROUND){rightBackground=id==RIGHT_BACKGROUND;rightRefresh();return;}
  if(id==RIGHT_IMPORT){import(rightBackground?RIGHT_IMPORT:IMPORT_MEDIA);refresh();return;}
  if(id==RIGHT_MEDIA||id==RIGHT_PREPARE){
   auto i=gallerySelection();
   bool selected=i>=0&&static_cast<size_t>(i)<rightCatalog.size();
   EnableWindow(get(RIGHT_PREPARE),selected);
   if(!selected)return;
   if(!rightBackground&&(id==RIGHT_PREPARE||(id==RIGHT_MEDIA&&event==LBN_SELCHANGE)))prepare(rightCatalog[i]);
   else if(rightBackground&&id==RIGHT_PREPARE){
    if(!eng.preview){MessageBoxW(win,L"Pilih bahan Preview sebelum memilih latar.",L"Latar",MB_OK);return;}
    if(rightCatalog[i].background.empty()){MessageBoxW(win,L"Latar ini tidak memiliki berkas yang tersedia.",L"Latar",MB_OK);return;}
    eng.setPreviewBackground(rightCatalog[i].background);
   }
   refresh();return;
  }
  if(id==RESTORE_DATABASE||id==RESTORE_MEDIA){restoreLegacyBackup(id==RESTORE_MEDIA);return;}
  if(id==CHECK_SCHEDULE){checkSchedule();return;}
  if(id==MEDIA_DETAILS){MessageBoxW(win,mediaDetails.empty()?L"Tidak ada laporan media saat ini.":mediaDetails.c_str(),L"Status media",MB_OK|MB_ICONINFORMATION);return;}
  if(id==EDIT_SONG){editSelectedSong();refresh();return;}
  if(id==SHOW_HELP){
   MessageBoxW(win,L"Pilih bahan di Jadwal atau Pustaka untuk mengisi Preview.\n\n"
    L"F5: Go Live   |   F6: Stop\nF7: pilih layar Audiens   |   F8: pilih layar Panggung\n"
    L"Ctrl+B: Black   |   Ctrl+Shift+C: Clear   |   Ctrl+L: Logo\nCtrl+S: Simpan jadwal\n\n"
    L"Klik kanan item Jadwal untuk geser atau duplikat. Buka dan Simpan bisa memakai file atau riwayat.\n"
    L"Alat > Periksa Jadwal membantu cek berkas dan layar tanpa mengubah Live.",L"Panduan cepat Worship Deck",MB_OK|MB_ICONINFORMATION);return;
  }
  if(id==NEW_SONG){
   Item item;
   if(DialogBoxParamW(GetModuleHandleW(nullptr),MAKEINTRESOURCEW(10),win,songDialog,reinterpret_cast<LPARAM>(&item))==IDOK){
    lib->addSong(item);invalidateRemotePreviewCatalog();switchCatalog(SONGS);
   }return;
  }
  if(id==BACKGROUND&&!eng.preview){MessageBoxW(win,L"Pilih item Preview terlebih dahulu.",L"Latar Preview",MB_OK);return;}
  if(id==IMPORT_SONG||id==IMPORT_BIBLE||id==IMPORT_MEDIA||id==BACKGROUND){import(id);refresh();return;}
  auto r=sel(resource),q=sel(schedule);
  if(id==RES&&r>=0&&static_cast<size_t>(r)<catalog.size()){
   if(category!=LOAD&&event==LBN_SELCHANGE)prepare(catalog[r]);
   if(category==LOAD&&event==LBN_DBLCLK){
    if(!queue.empty()&&MessageBoxW(win,L"Ganti jadwal kerja? Live tetap tidak berubah.",L"Buka jadwal",MB_YESNO|MB_DEFBUTTON2)!=IDYES)return;
    nav.replace(eng,queue,lib->loadSchedule(catalog[r].id));fill(schedule,queue);
   }
  }
  if(id==SCHED&&event==LBN_SELCHANGE&&q>=0&&static_cast<size_t>(q)<queue.size())prepare(queue[q]);
  if(id==PRE&&event==LBN_SELCHANGE&&sel(preview)>=0)eng.previewJump(sel(preview));
  if(id==LIVE&&event==LBN_DBLCLK&&sel(live)>=0)eng.jump(sel(live));
  if(id==SONGS||id==BIBLE){switchCatalog(id);refresh();return;}
  if(id==FIND){cat();refresh();return;}
  if(id==QUEUE_PREPARE){
   if(q>=0&&static_cast<size_t>(q)<queue.size()){prepare(queue[q]);refresh();}
   return;
  }
  if(id==RELINK_MEDIA||id==RELINK_BACKGROUND){
   openRelink(q,id==RELINK_MEDIA?relink::Field::Media:relink::Field::Background);return;
  }
  if(id==QUEUE_UP||id==QUEUE_DOWN||id==QUEUE_DUPLICATE){
   auto edit=id==QUEUE_UP?QueueEdit::MoveUp:id==QUEUE_DOWN?QueueEdit::MoveDown:QueueEdit::Duplicate;
   if(q>=0){
    const bool relinked=id==QUEUE_DUPLICATE&&static_cast<size_t>(q)<queue.size()&&sessionRelinks.count(queue[q].queueToken);
    if(auto selected=id==QUEUE_DUPLICATE?nav.duplicate(queue,static_cast<size_t>(q)):editQueue(queue,static_cast<size_t>(q),edit)){
     if(relinked)sessionRelinks.insert(queue[*selected].queueToken);
     fill(schedule,queue);
     SendMessageW(schedule,LB_SETCURSEL,*selected,0);
     SendMessageW(schedule,LB_SETTOPINDEX,*selected>2?*selected-2:0,0);
    }
   }
   return;
  }
  if(id==ADD&&eng.preview){
   const bool relinked=sessionRelinks.count(eng.preview->queueToken)!=0;
   const auto i=nav.append(queue,*eng.preview);
   if(relinked)sessionRelinks.insert(queue[i].queueToken);
   fill(schedule,queue);SendMessageW(schedule,LB_SETCURSEL,i,0);
  }
  if(id==REMOVE&&q>=0&&static_cast<size_t>(q)<queue.size()){queue.erase(queue.begin()+q);fill(schedule,queue);}
  if(id==SAVE_HISTORY&&!queue.empty()){
   if(std::any_of(queue.begin(),queue.end(),[this](const Item& i){return sessionRelinks.count(i.queueToken)!=0;})){
    MessageBoxW(win,L"Jadwal memuat tautan pengganti khusus sesi ini dan belum bisa disimpan ke riwayat. Riwayat tidak berubah.",L"Simpan ke riwayat",MB_OK|MB_ICONWARNING);
    return;
   }
   if(std::any_of(queue.begin(),queue.end(),[](const Item& i){return static_cast<bool>(i.imageOwner);})){
    MessageBoxW(win,L"Jadwal ini memuat PNG paket. Simpan sebagai file .abw; riwayat belum mendukungnya.",L"Simpan ke riwayat",MB_OK|MB_ICONINFORMATION);
    return;
   }
   SYSTEMTIME t{};GetLocalTime(&t);wchar_t title[100]{};
   swprintf_s(title,L"Jadwal %04u-%02u-%02u %02u.%02u.%02u",t.wYear,t.wMonth,t.wDay,t.wHour,t.wMinute,t.wSecond);
   lib->saveSchedule(title,queue);if(category==LOAD)cat();
   MessageBoxW(win,title,L"Salinan jadwal tersimpan",MB_OK);
  }
  if(id==GO||id==LIVE_ITEM_PREV||id==LIVE_ITEM_NEXT){
   screens.refresh(win,eng); // Consume authoritative Audience loss before changing the Live item.
   const auto result=id==GO?nav.goLive(eng,queue):
    nav.move(eng,queue,id==LIVE_ITEM_PREV?LiveItemStep::Previous:LiveItemStep::Next);
   if(result==LiveQueueResult::Changed){
    if(remoteTool)remoteTool->sync(true); // New Live occurrence; duplicate IDs are distinct.
    playing.stop();lpath.clear();slides(live,eng.live,eng.liveIndex);slides(preview,eng.preview,eng.previewIndex);
   }else if(result==LiveQueueResult::StalePreview){
    MessageBoxW(win,L"Item Preview berasal dari jadwal sebelumnya. Pilih ulang bahan yang mau ditampilkan.",L"Go Live",MB_OK);
   }
  }
  if(id==STOP){eng.stop();if(remoteTool)remoteTool->sync(true);slides(live,eng.live,0);}
  if(id==NEXT)eng.next();
  if(id==BEFORE)eng.previous();
  if(id==NEXT||id==BEFORE||id==LIVE)SendMessageW(live,LB_SETCURSEL,eng.liveIndex,0);
  if(id==BLACK)eng.toggle(Mode::Black);
  if(id==CLEAR)eng.toggle(Mode::Clear);
  if(id==LOGO)eng.toggle(Mode::Logo);
  if(remoteTool&&(id==NEXT||id==BEFORE||id==LIVE||id==BLACK||id==CLEAR||id==LOGO))remoteTool->sync();
  if(id==BLACK||id==CLEAR||id==LOGO||id==GO||id==STOP)for(int button:{BLACK,CLEAR,LOGO})InvalidateRect(get(button),nullptr,FALSE);
  if(id==AUDIENCE){
   screens.refresh(win,eng);refreshTextFade(); // Consume/abort hold before reselect.
   if(remoteTool)remoteTool->sync(); // Drain loss before reselect can clear hold.
   screens.toggleAudience(win,eng);
   if(remoteTool)remoteTool->sync();
  }
  if(id==STAGE)screens.toggleStage(win,eng);
  refresh();
 }
 void paint(HDC dc,RECT r,bool pre,bool stage=false,bool audience=false){
  const auto safe=[&]{return !audience||(!eng.pending&&screens.audienceOpen());};
  if(!safe()){FillRect(dc,&r,static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH)));return;}
  if(!pre&&!stage&&eng.live&&eng.live->media.empty()&&eng.mode==Mode::Normal&&!eng.pending&&
     liveAlpha<1.f&&eng.liveIndex<eng.live->slides.size()){
   const auto& line=eng.live->slides[eng.liveIndex];
   if(textFade.draw(dc,r,liveAlpha,
      [&](HDC surface,RECT frame){playing.draw(surface,frame);},
      [&](HDC surface,RECT frame){paintText(surface,frame,false,line,true);},safe))return;
  }
  FillRect(dc,&r,static_cast<HBRUSH>(GetStockObject(BLACK_BRUSH)));
  const auto& item=pre?eng.preview:eng.live;
  auto i=pre?eng.previewIndex:eng.liveIndex;
  auto mode=pre?Mode::Normal:eng.mode;
  std::wstring t;
  if(stage){
   if(item&&i<item->slides.size())t=L"Sekarang\n"+item->slides[i];
   if(item&&i+1<item->slides.size())t+=L"\n\nBerikutnya\n"+item->slides[i+1];
   if(item&&!item->notes.empty())t+=L"\n\nCatatan panggung\n"+item->notes;
  }else if(mode==Mode::Logo)t=L"ANGGUR BARU";
  else if(mode!=Mode::Black){
   if(pre)still.draw(dc,r);else playing.draw(dc,r);
   if(mode==Mode::Normal&&item&&i<item->slides.size())t=item->slides[i];
  }
  paintText(dc,r,stage,t);
 }
 void paintText(HDC dc,RECT r,bool stage,const std::wstring& t,bool grayscaleMask=false){
  if(t.empty()||IsRectEmpty(&r))return;
  const int width=r.right-r.left,height=r.bottom-r.top;
  InflateRect(&r,-width/16,-height/16);
  SetBkMode(dc,TRANSPARENT);SetTextColor(dc,RGB(255,255,255));
  std::wstring normalized;normalized.reserve(t.size());
  for(size_t k=0;k<t.size();++k){if(t[k]==L'\r'){if(k+1<t.size()&&t[k+1]==L'\n')continue;normalized+=L'\n';}
    else normalized+=t[k];}
  const int usableWidth=r.right-r.left,usableHeight=r.bottom-r.top;
  if(usableWidth<=0||usableHeight<=0)return;
  for(int sz=std::max(8,std::min(width/11,height/(stage?11:6)));;sz=std::max(8,sz-2)){
   auto f=CreateFontW(-sz,0,0,0,FW_SEMIBOLD,FALSE,FALSE,FALSE,DEFAULT_CHARSET,0,0,grayscaleMask?ANTIALIASED_QUALITY:CLEARTYPE_QUALITY,0,L"Segoe UI");
   if(!f)return;
   auto old=SelectObject(dc,f);
   TEXTMETRICW metrics{};GetTextMetricsW(dc,&metrics);
   const int advance=std::max(1,static_cast<int>(metrics.tmHeight+metrics.tmExternalLeading));
   const size_t maxLines=std::max(1,usableHeight/advance);
   std::vector<std::wstring> lines;bool overflow=false;size_t start=0;
   do{
    const auto end=normalized.find(L'\n',start);
    const auto goal=end==std::wstring::npos?normalized.size():end;
    if(start==goal)lines.emplace_back();
    while(start<goal){
     int fit=0;SIZE size{};
     GetTextExtentExPointW(dc,normalized.data()+start,static_cast<int>(goal-start),usableWidth,&fit,nullptr,&size);
     size_t take=std::max(1,fit);
     if(start+take<goal){
      auto space=normalized.find_last_of(L" \t",start+take-1);
      if(space!=std::wstring::npos&&space>start)take=space-start;
      if(take>1&&normalized[start+take-1]>=0xD800&&normalized[start+take-1]<=0xDBFF)--take;
     }
     lines.emplace_back(normalized.substr(start,take));start+=take;
     while(start<goal&&(normalized[start]==L' '||normalized[start]==L'\t'))++start;
     if(lines.size()>maxLines){overflow=true;break;}
    }
    if(overflow||lines.size()>maxLines){overflow=true;break;}
    if(end==std::wstring::npos)break;
    start=goal+1;
   }while(start<=normalized.size());
   if(!overflow||sz==8){
    if(lines.size()>maxLines)lines.resize(maxLines);
    int y=r.top+std::max(0,(usableHeight-static_cast<int>(lines.size())*advance)/2);
    for(const auto& line:lines){
     SIZE extent{};GetTextExtentPoint32W(dc,line.c_str(),static_cast<int>(line.size()),&extent);
     ExtTextOutW(dc,r.left+std::max<LONG>(0,(usableWidth-extent.cx)/2),y,ETO_CLIPPED,&r,line.c_str(),static_cast<UINT>(line.size()),nullptr);
     y+=advance;
    }
   }
   SelectObject(dc,old);DeleteObject(f);
   if(!overflow||sz==8)break;
  }
 }
 void create(){
  dpi=operator_dpi::windowDpi(win);
  style=operator_theme::systemTheme();
  font=operator_theme::font(dpi,operator_theme::Type::Body);
  strong=operator_theme::font(dpi,operator_theme::Type::Button,FW_SEMIBOLD);
  panel=CreateSolidBrush(style.panel);
  for(int id:{RES,SCHED,PRE,LIVE})make(L"LISTBOX",L"",id,WS_TABSTOP|WS_VSCROLL|LBS_NOTIFY|LBS_NOINTEGRALHEIGHT|LBS_OWNERDRAWFIXED|LBS_HASSTRINGS,WS_EX_CLIENTEDGE);
  INITCOMMONCONTROLSEX cc{sizeof(cc),ICC_LISTVIEW_CLASSES};
  if(!InitCommonControlsEx(&cc))throw std::runtime_error("Media gallery");
  make(WC_LISTVIEWW,L"Pustaka media dan latar",RIGHT_MEDIA,WS_TABSTOP|LVS_ICON|LVS_SINGLESEL|LVS_SHOWSELALWAYS|LVS_AUTOARRANGE|LVS_NOLABELWRAP|LVS_SHAREIMAGELISTS,WS_EX_CLIENTEDGE);
  resource=get(RES);schedule=get(SCHED);preview=get(PRE);live=get(LIVE);rightList=get(RIGHT_MEDIA);
  if(!rightList)throw std::runtime_error("Media gallery");
  galleryIcons=ImageList_Create(galleryW,galleryH,ILC_COLOR32,4,8);
  ListView_SetImageList(rightList,galleryIcons,LVSIL_NORMAL);
  ListView_SetExtendedListViewStyleEx(rightList,LVS_EX_LABELTIP,LVS_EX_LABELTIP);
  ListView_SetBkColor(rightList,style.panel);
  ListView_SetTextBkColor(rightList,style.panel);
  ListView_SetTextColor(rightList,style.text);
  ListView_SetIconSpacing(rightList,operator_theme::px(72,dpi),operator_theme::px(66,dpi));
  make(L"STATIC",L"JADWAL",250);make(L"STATIC",L"PUSTAKA",251);
  make(L"STATIC",L"PREVIEW",252);make(L"STATIC",L"LIVE",253);make(L"STATIC",L"◆ ANGGUR BARU",254,SS_CENTERIMAGE|SS_ENDELLIPSIS);
  for(int id:{255,256,257,258,259,260,261,262})make(L"STATIC",L"",id,SS_ENDELLIPSIS);
  make(L"STATIC",L"",STATUS,SS_LEFTNOWORDWRAP);status=get(STATUS);
  make(L"EDIT",L"",QUERY,WS_TABSTOP|ES_AUTOHSCROLL,WS_EX_CLIENTEDGE);query=get(QUERY);
  make(L"EDIT",L"",RIGHT_FILTER,WS_TABSTOP|ES_AUTOHSCROLL,WS_EX_CLIENTEDGE);
  SendMessageW(get(RIGHT_FILTER),0x1501,TRUE,reinterpret_cast<LPARAM>(L"Cari media atau latar..."));
  SendMessageW(query,0x1501,TRUE,reinterpret_cast<LPARAM>(L"Rujukan atau kata kunci"));
  make(L"ABWCanvas",L"",PC);make(L"ABWCanvas",L"",LC);
  const std::pair<int,const wchar_t*> buttons[]={
   {SONGS,L"Lagu"},{BIBLE,L"Alkitab"},{MEDIA,L"Media"},{ADD,L"Tambah"},{REMOVE,L"Hapus"},{QUEUE_UP,L"Naik"},{QUEUE_DOWN,L"Turun"},
   {GO,L"GO LIVE (F5)"},{TRANSITION_PICK,L"Transisi: Cut"},{STOP,L"Stop (F6)"},{LIVE_ITEM_PREV,L"« Item"},{LIVE_ITEM_NEXT,L"Item »"},{BEFORE,L"Sebelum"},{NEXT,L"Berikut"},{BLACK,L"Black"},
   {CLEAR,L"Clear"},{LOGO,L"Logo"},{AUDIENCE,L"Audiens"},{STAGE,L"Panggung"},
   {FIND,L"Cari ayat"},{SAVE,L"Simpan"},{LOAD,L"Buka"},{RIGHT_BACKGROUND,L"Latar"},{RIGHT_IMPORT,L"Impor..."},{RIGHT_PREPARE,L"Pratinjau"},{NEW_SONG,L"+ Lagu"},{CHECK_SCHEDULE,L"Periksa"}};
  for(const auto& b:buttons)make(L"BUTTON",b.second,b.first,WS_TABSTOP|BS_OWNERDRAW);
  for(int id:{250,251,252,253,254})SendMessageW(get(id),WM_SETFONT,reinterpret_cast<WPARAM>(strong),TRUE);
  HMENU menu=CreateMenu();
  auto submenu=[&](const wchar_t* title,std::initializer_list<std::pair<int,const wchar_t*>> items){
   HMENU inner=CreatePopupMenu();for(const auto& item:items){
    if(!item.first)AppendMenuW(inner,MF_SEPARATOR,0,nullptr);
    else AppendMenuW(inner,MF_STRING,item.first,item.second);
   }
   AppendMenuW(menu,MF_POPUP,reinterpret_cast<UINT_PTR>(inner),title);
   return inner;
  };
  submenu(L"Berkas",{{OPEN_SCHEDULE_FILE,L"Buka file jadwal..."},{SAVE_SCHEDULE_FILE,L"Simpan sebagai file..."},
                    {0,nullptr},{RESTORE_DATABASE,L"Pulihkan cadangan ke profil baru..."}});
  submenu(L"Jadwal",{{OPEN_SCHEDULE_FILE,L"Cari file jadwal..."},{LOAD_HISTORY,L"Buka dari riwayat"},
                    {0,nullptr},{IMPORT_EWS,L"Impor jadwal EasyWorship (.ews)..."},{OPEN_TEXT_SCHEDULE_FILE,L"Buka .abw sebagai teks saja..."},{SAVE_HISTORY,L"Simpan ke riwayat"},
                    {0,nullptr},{QUEUE_UP,L"Geser ke atas\tAlt+↑"},{QUEUE_DOWN,L"Geser ke bawah\tAlt+↓"},{QUEUE_DUPLICATE,L"Duplikat item"},{0,nullptr},{QUEUE_PREPARE,L"Siapkan item ke Preview"},{RELINK_MEDIA,L"Cari pengganti media..."},{RELINK_BACKGROUND,L"Cari pengganti latar..."}});
  submenu(L"Lagu",{{SONGS,L"Pustaka lagu"},{NEW_SONG,L"Lagu baru..."},{EDIT_SONG,L"Edit lagu terpilih..."},{IMPORT_SONG,L"Impor lagu teks UTF-8..."}});
  submenu(L"Alkitab",{{BIBLE,L"Cari ayat"},{IMPORT_BIBLE,L"Impor paket Alkitab..."}});
  submenu(L"Media",{{MEDIA,L"Pustaka media"},{IMPORT_MEDIA,L"Impor gambar atau video..."},{RIGHT_BACKGROUND,L"Pustaka latar"},
                  {BACKGROUND,L"Pilih berkas latar untuk Preview..."}});
  transitionMenu=submenu(L"Live",{{GO,L"Go Live\tF5"},{STOP,L"Stop\tF6"},{AUDIENCE,L"Audiens\tF7"},{STAGE,L"Panggung\tF8"},{LIVE_ITEM_PREV,L"Item sebelumnya\tPage Up"},{LIVE_ITEM_NEXT,L"Item berikutnya\tPage Down"},
                  {0,nullptr},{LOGO,L"Logo\tCtrl+L"},{CLEAR,L"Clear\tCtrl+Shift+C"},{BLACK,L"Black\tCtrl+B"},{0,nullptr},{TRANSITION_CUT,cutLabel},{TRANSITION_FADE,fadeLabel}});
  submenu(L"Alat",{{CHECK_SCHEDULE,L"Periksa Jadwal"},{MEDIA_DETAILS,L"Status media"},{RESTORE_DATABASE,L"Pulihkan cadangan ke profil baru..."},
                   {RESTORE_MEDIA,L"Pulihkan cadangan bersama media ke profil baru..."},{0,nullptr},{REMOTE_HP,L"Remote HP..."}});
  submenu(L"Bantuan",{{SHOW_HELP,L"Panduan cepat"}});
  SetMenu(win,menu);
  markTransition();
  cat();rightRefresh();SetTimer(win,1,120,nullptr);
 }
 bool paintList(const DRAWITEMSTRUCT& d){
  if(d.CtlType!=ODT_LISTBOX)return false;
  const bool selected=(d.itemState&ODS_SELECTED)!=0;
  auto rect=d.rcItem;
  operator_theme::fill(d.hDC,rect,selected?style.selection:style.panel);
  if(d.itemID==static_cast<UINT>(-1))return true;
  const auto n=static_cast<size_t>(d.itemID);
  std::wstring title,info,badge; COLORREF chip=style.accent;
  if(d.CtlID==PRE||d.CtlID==LIVE){
   const auto& item=d.CtlID==PRE?eng.preview:eng.live;
   if(item&&n<item->slides.size()){
    info=item->slides[n];for(auto& ch:info)if(ch==L'\n'||ch==L'\r')ch=L' ';
    const auto section=operatorSection(item->slideSection(n),item->kind==ItemKind::Song);
     title=section.empty()?info:section+L"  |  "+info;
     info.clear();badge=std::to_wstring(n+1);chip=d.CtlID==PRE?style.preview:style.live;
   }
  }else{
   const auto& items=d.CtlID==SCHED?queue:d.CtlID==RIGHT_MEDIA?rightCatalog:catalog;
   if(n<items.size()){
    const auto& item=items[n];title=item.title;
    if(d.CtlID==SCHED){
     const bool staged=item.queueToken&&eng.preview&&eng.preview->queueToken==item.queueToken;
     const bool liveNow=item.queueToken&&eng.live&&eng.live->queueToken==item.queueToken;
     if(staged||liveNow){
      const LONG rail=operator_theme::px(2,dpi);LONG x=rect.left+operator_theme::px(3,dpi);
      if(staged){operator_theme::fill(d.hDC,{x,rect.top,x+rail,rect.bottom},style.highContrast?style.text:style.preview);x+=rail;}
      if(liveNow)operator_theme::fill(d.hDC,{x,rect.top,x+rail,rect.bottom},style.highContrast?style.text:style.live);
     }
     switch(item.kind){
      case ItemKind::Song:badge=L"L";info=L"Lagu";chip=style.accent;break;
      case ItemKind::Scripture:badge=L"A";info=L"Ayat";chip=style.preview;break;
      case ItemKind::Media:badge=L"M";info=L"Media";chip=style.ready;break;
      case ItemKind::Background:badge=L"T";info=L"Latar";chip=style.ready;break;
      case ItemKind::Blank:badge=L"K";info=L"Kosong";chip=style.muted;break;
      case ItemKind::Logo:badge=L"G";info=L"Logo";chip=style.warning;break;
      default:badge=L"?";info=L"Materi";chip=style.muted;break;
     }
     if(staged)info+=L" · Preview";
     if(liveNow)info+=L" · Live";
     if(!item.notes.empty())info+=L" · Catatan";
    }
   }
  }
  const auto pad=operator_theme::px(d.CtlID==SCHED?10:8,dpi),line=operator_theme::px(19,dpi);
  if(selected){RECT rail{rect.left,rect.top,rect.left+operator_theme::px(3,dpi),rect.bottom};operator_theme::fill(d.hDC,rail,style.accent);}
  InflateRect(&rect,-pad,0);SetBkMode(d.hDC,TRANSPARENT);
  if(d.CtlID==PRE||d.CtlID==LIVE){
   operator_theme::fill(d.hDC,{rect.left,rect.bottom-1,rect.right,rect.bottom},style.softBorder);
  }
  if(!badge.empty()){
   const bool slide=d.CtlID==PRE||d.CtlID==LIVE;
   const int size=operator_theme::px(slide?20:23,dpi),reserve=operator_theme::px(slide?0:27,dpi);
   LONG y=rect.top+(rect.bottom-rect.top-size)/2;
   RECT tile{rect.left,y,rect.left+size,y+size};
   operator_theme::fill(d.hDC,tile,style.highContrast?GetSysColor(COLOR_HIGHLIGHT):chip);
   auto prior=SelectObject(d.hDC,strong);
   SetTextColor(d.hDC,style.highContrast?GetSysColor(COLOR_HIGHLIGHTTEXT):RGB(255,255,255));
   DrawTextW(d.hDC,badge.c_str(),-1,&tile,DT_SINGLELINE|DT_VCENTER|DT_CENTER|DT_NOPREFIX);
   if(!slide){RECT ordinal{rect.right-reserve,rect.top,rect.right,rect.bottom};
   const auto position=std::to_wstring(n+1);
   SetTextColor(d.hDC,selected?style.text:style.muted);
   DrawTextW(d.hDC,position.c_str(),-1,&ordinal,DT_SINGLELINE|DT_VCENTER|DT_RIGHT|DT_NOPREFIX);
   }
   SelectObject(d.hDC,prior);
   rect.left+=size+pad;rect.right-=reserve;
  }
  const auto rowText=[&](const std::wstring& text,RECT lineRect,HFONT f,COLORREF color){
   SetTextColor(d.hDC,color);auto previous=SelectObject(d.hDC,f);
   DrawTextW(d.hDC,text.c_str(),-1,&lineRect,DT_SINGLELINE|DT_LEFT|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);
   SelectObject(d.hDC,previous);
  };
  if(info.empty())rowText(title,rect,selected?strong:font,style.text);
  else{
   const LONG top=rect.top+std::max<LONG>(0,(rect.bottom-rect.top-2*line)/2);
   rowText(title,{rect.left,top,rect.right,top+line},strong,style.text);
   rowText(info,{rect.left,top+line,rect.right,top+2*line},font,selected?style.text:style.muted);
  }
  if(d.itemState&ODS_FOCUS){InflateRect(&rect,-2,-2);DrawFocusRect(d.hDC,&rect);}
  return true;
 }
 bool paintButton(const DRAWITEMSTRUCT& d){
  if(d.CtlType!=ODT_BUTTON)return false;
  operator_theme::ButtonState state{};
  state.primary=d.CtlID==GO;
  state.disabled=(d.itemState&ODS_DISABLED)!=0;
  state.pressed=(d.itemState&ODS_SELECTED)!=0;
  state.focused=(d.itemState&ODS_FOCUS)!=0;
  state.selected=(d.CtlID==SONGS&&category==SONGS)||(d.CtlID==BIBLE&&category==BIBLE)||
    (d.CtlID==MEDIA&&!rightBackground)||(d.CtlID==RIGHT_BACKGROUND&&rightBackground)||
    (d.CtlID==BLACK&&eng.mode==Mode::Black)||(d.CtlID==CLEAR&&eng.mode==Mode::Clear)||(d.CtlID==LOGO&&eng.mode==Mode::Logo);
  operator_theme::paintButton(d.hDC,d.rcItem,style,state,dpi);
  const auto colors=operator_theme::buttonColors(style,state);
  RECT rect=d.rcItem;InflateRect(&rect,-operator_theme::px(3,dpi),0);
  wchar_t label[100]{};GetWindowTextW(d.hwndItem,label,100);
  if(d.CtlID==TRANSITION_PICK){
   const auto fade=fadeSetting.kind==transition::Kind::Fade;
   const bool wide=d.rcItem.right-d.rcItem.left>=operator_theme::px(100,dpi);
   lstrcpynW(label,wide?(fade?L"Transisi: Fade \u25BE":L"Transisi: Cut \u25BE"):(fade?L"Fade \u25BE":L"Cut \u25BE"),100);
  }
  SetBkMode(d.hDC,TRANSPARENT);SetTextColor(d.hDC,colors.text);
  auto prev=SelectObject(d.hDC,(state.primary||state.selected)?strong:font);
  DrawTextW(d.hDC,label,-1,&rect,DT_SINGLELINE|DT_CENTER|DT_VCENTER|DT_END_ELLIPSIS|DT_NOPREFIX);
  SelectObject(d.hDC,prev);return true;
 }
 static RECT native(abw::layout::Rect r){return {r.x,r.y,r.x+r.w,r.y+r.h};}
 void background(HDC dc){
  RECT area{};GetClientRect(win,&area);operator_theme::fill(dc,area,style.bg);
  const auto g=abw::layout::calculate(area.right,area.bottom,dpi,leftSplitDip);
  if(!g.supported)return;
  operator_theme::paintChrome(dc,native(g.toolbar),style,dpi);
  operator_theme::paintPanel(dc,native(g.left),style);
  operator_theme::paintPanel(dc,native(g.preview),style);
  operator_theme::paintPanel(dc,native(g.live),style);
  operator_theme::paintPanel(dc,native(g.status),style,true);
  const auto leftRule=RECT{g.library.x,g.library.y-operator_theme::px(4,dpi),
    abw::layout::right(g.library),g.library.y-operator_theme::px(3,dpi)};
  const auto grip=g.leftSplitter;
  const int gripMiddle=grip.y+grip.h/2;
  operator_theme::fill(dc,{grip.x,gripMiddle,abw::layout::right(grip),gripMiddle+1},style.softBorder);
  const int center=grip.x+grip.w/2, half=operator_theme::px(12,dpi);
  operator_theme::fill(dc,{center-half,gripMiddle,center+half,gripMiddle+operator_theme::px(2,dpi)},
                        leftSplitDragging?style.accent:style.border);
  const auto rightRule=RECT{g.media.x,g.media.y-operator_theme::px(4,dpi),
    abw::layout::right(g.media),g.media.y-operator_theme::px(3,dpi)};
  operator_theme::fill(dc,leftRule,style.border);operator_theme::fill(dc,rightRule,style.border);
 }
 void rescale(UINT scale){
  auto body=operator_theme::font(scale,operator_theme::Type::Body);
  auto heading=operator_theme::font(scale,operator_theme::Type::Button,FW_SEMIBOLD);
  if(!body||!heading){if(body)DeleteObject(body);if(heading)DeleteObject(heading);return;}
  auto previous=font,previousHeading=strong;
  font=body;strong=heading;dpi=scale;
  for(auto h=GetWindow(win,GW_CHILD);h;h=GetWindow(h,GW_HWNDNEXT)){
   auto id=GetDlgCtrlID(h);
   SendMessageW(h,WM_SETFONT,reinterpret_cast<WPARAM>(id>=250&&id<=254?strong:font),TRUE);
   if(id==RES||id==SCHED||id==PRE||id==LIVE)
     SendMessageW(h,LB_SETITEMHEIGHT,0,operator_theme::px(id==SCHED?37:id==PRE||id==LIVE?25:26,dpi));
    if(id==RIGHT_MEDIA)ListView_SetIconSpacing(h,operator_theme::px(72,dpi),operator_theme::px(66,dpi));
  }
  if(previous)DeleteObject(previous);if(previousHeading)DeleteObject(previousHeading);
 }
 bool onLeftSplit(POINT point) const {
  RECT r{};GetClientRect(win,&r);
  const auto g=abw::layout::calculate(r.right,r.bottom,dpi,leftSplitDip);
  const auto a=g.leftSplitter;const RECT split{a.x,a.y,abw::layout::right(a),abw::layout::bottom(a)};
  return g.supported&&PtInRect(&split,point);
 }
 void dragLeftSplit(int y){
  RECT r{};GetClientRect(win,&r);
  const auto request=leftSplitStartDip+MulDiv(y-leftSplitGrabY,96,dpi);
  const auto g=abw::layout::calculate(r.right,r.bottom,dpi,request);
  const auto orig=abw::layout::calculate(r.right,r.bottom,dpi);
  if(g.supported)leftSplitDip=MulDiv(g.schedule.h-orig.schedule.h,96,dpi);
  layout();
 }
 void layout(){
  RECT r{};GetClientRect(win,&r);
  using abw::layout::Rect;
  const auto g=abw::layout::calculate(r.right,r.bottom,dpi,leftSplitDip);
  if(!g.supported)return;
  auto px=[&](int n){return operator_theme::px(n,dpi);};
  auto set=[&](int id,Rect spot){MoveWindow(get(id),spot.x,spot.y,std::max(1,spot.w),std::max(1,spot.h),TRUE);};
  auto row=[&](std::initializer_list<int> ids,Rect spot){
   int n=static_cast<int>(ids.size()),i=0,gap=px(5);
   for(int id:ids){
    const int left=(spot.w+gap)*i/n;++i;
    set(id,{spot.x+left,spot.y,(spot.w+gap)*i/n-left-gap,spot.h});
   }
  };
  const bool compact=r.right<px(920);
  const auto title=px(compact?156:178),transitionWidth=px(compact?66:108);
  const auto right=px(316)+transitionWidth;
  set(254,{px(12),0,title-px(19),g.toolbar.h});
  if(r.right>=px(1100)){
   const auto actionsEnd=abw::layout::right(g.preview)-px(7);
   const auto goX=actionsEnd-px(104),transitionX=goX-transitionWidth-px(7);
   row({LOAD,SAVE,NEW_SONG,CHECK_SCHEDULE},{title,px(8),transitionX-title-px(10),px(30)});
   set(TRANSITION_PICK,{transitionX,px(8),transitionWidth,px(30)});
   set(GO,{goX,px(8),px(104),px(30)});
   row({LOGO,BLACK,CLEAR},{r.right-px(190),px(8),px(183),px(30)});
  }else{
   row({LOAD,SAVE,NEW_SONG,CHECK_SCHEDULE},{title,px(8),r.right-title-right-px(6),px(30)});
   set(GO,{r.right-right,px(8),px(104),px(30)});
   set(TRANSITION_PICK,{r.right-right+px(111),px(8),transitionWidth,px(30)});
   row({LOGO,BLACK,CLEAR},{r.right-right+px(118)+transitionWidth,px(8),right-px(130)-transitionWidth,px(30)});
  }
  set(250,{g.scheduleHeader.x,g.scheduleHeader.y+px(4),g.scheduleHeader.w,px(24)});
  auto table=g.scheduleRows;const int rail=px(62),railGap=px(5);
  table.w-=rail+railGap;set(SCHED,table);
  int railY=table.y;const auto railX=abw::layout::right(table)+railGap;
  const int railH=std::min(px(26),(table.h-3*px(3))/4);
  for(int id:{ADD,REMOVE,QUEUE_UP,QUEUE_DOWN}){set(id,{railX,railY,rail,railH});railY+=railH+px(3);}
  set(251,{g.libraryTabs.x,g.libraryTabs.y+px(4),px(70),px(23)});
  row({SONGS,BIBLE},{g.libraryTabs.x+px(73),g.libraryTabs.y,g.libraryTabs.w-px(73),g.libraryTabs.h});
  auto leftRows=g.libraryRows;leftRows.y-=g.libraryActions.h;leftRows.h+=g.libraryActions.h;set(RES,leftRows);
  auto find=g.librarySearch;set(QUERY,{find.x,find.y,find.w-px(91),find.h});set(FIND,{abw::layout::right(find)-px(86),find.y,px(86),find.h});
  set(252,{g.previewHeader.x,g.previewHeader.y,g.previewHeader.w,px(20)});
  set(255,{g.previewHeader.x,g.previewHeader.y+px(22),g.previewHeader.w,px(21)});
  set(PRE,g.previewRows);set(PC,g.previewCanvas);
  set(253,{g.liveHeader.x,g.liveHeader.y,px(48),px(19)});
  set(257,{g.liveHeader.x+px(50),g.liveHeader.y,px(165),px(19)});
  set(256,{g.liveHeader.x,g.liveHeader.y+px(22),g.liveHeader.w-px(175),px(21)});
  row({AUDIENCE,STAGE},{abw::layout::right(g.liveHeader)-px(169),g.liveHeader.y+px(5),px(169),px(27)});
  set(LC,g.liveCanvas);row({LIVE_ITEM_PREV,BEFORE,NEXT,LIVE_ITEM_NEXT,STOP},g.transport);
  auto liveRows=g.segments;liveRows.h+=g.notes.h;set(LIVE,liveRows);
  auto tabs=g.mediaTabs;
  row({MEDIA,RIGHT_BACKGROUND},{tabs.x,tabs.y,px(150),tabs.h});
  row({RIGHT_IMPORT,RIGHT_PREPARE},{abw::layout::right(tabs)-px(164),tabs.y,px(164),tabs.h});
  set(RIGHT_FILTER,{g.mediaSearch.x,g.mediaSearch.y+px(4),g.mediaSearch.w,g.mediaSearch.h-px(7)});
  set(RIGHT_MEDIA,g.mediaRows);
  auto hint=[&](int id,Rect spot){set(id,{spot.x+px(8),spot.y+px(11),spot.w-px(16),px(24)});};
  hint(258,table);hint(259,leftRows);hint(260,g.previewRows);hint(261,g.mediaRows);hint(262,liveRows);
  set(STATUS,{g.status.x+px(10),g.status.y+px(4),g.status.w-px(20),g.status.h-px(7)});
  InvalidateRect(win,nullptr,FALSE);
 }
};
App* app{};
LRESULT CALLBACK canvas(HWND w,UINT m,WPARAM p,LPARAM l){
 if(m==WM_ERASEBKGND)return 1;
 if(m==WM_PAINT){
  abw::screen_detail::PaintFrame frame(w);
  const auto dc=frame.dc;
  RECT r{};GetClientRect(w,&r);
  abw::screen_detail::paintOrBlack(dc,r,[&]{if(app){
   const bool isPreview=GetDlgCtrlID(w)==PC;
   if(isPreview?!app->eng.preview:!app->eng.live){
    operator_theme::fill(dc,r,app->style.canvas);
    const auto old=SelectObject(dc,app->strong);SetBkMode(dc,TRANSPARENT);SetTextColor(dc,app->style.text);
    DrawTextW(dc,isPreview?L"Preview siap":L"Monitor Live siap",-1,&r,DT_CENTER|DT_VCENTER|DT_SINGLELINE);
    SelectObject(dc,old);
   }else app->paint(dc,r,isPreview);
  }});
  return 0;}
 return DefWindowProcW(w,m,p,l);
}
LRESULT CALLBACK window(HWND w,UINT m,WPARAM p,LPARAM l){
 try{switch(m){
 case WM_CREATE:app->win=w;app->create();return 0;
 case WM_SIZE:app->layout();return 0;
 case WM_SETCURSOR:{
  if(LOWORD(l)!=HTCLIENT||reinterpret_cast<HWND>(p)!=w)break;
  POINT point{};if((app->leftSplitDragging||(GetCursorPos(&point)&&ScreenToClient(w,&point)&&app->onLeftSplit(point)))){
   SetCursor(LoadCursorW(nullptr,IDC_SIZENS));return TRUE;
  }
  break;
 }
 case WM_LBUTTONDOWN: case WM_LBUTTONDBLCLK:{
  POINT point{static_cast<short>(LOWORD(l)),static_cast<short>(HIWORD(l))};
  if(!app->onLeftSplit(point))break;
  if(m==WM_LBUTTONDBLCLK){app->leftSplitDip=0;app->layout();return 0;}
  SetCapture(w);
  app->leftSplitDragging=GetCapture()==w;
  app->leftSplitGrabY=point.y;app->leftSplitStartDip=app->leftSplitDip;app->layout();return 0;
 }
 case WM_MOUSEMOVE:
  if(app->leftSplitDragging&&GetCapture()==w){app->dragLeftSplit(static_cast<short>(HIWORD(l)));return 0;}break;
 case WM_LBUTTONUP:
  if(app->leftSplitDragging&&GetCapture()==w){app->dragLeftSplit(static_cast<short>(HIWORD(l)));ReleaseCapture();return 0;}break;
 case WM_CANCELMODE:
  if(app->leftSplitDragging&&GetCapture()==w)ReleaseCapture();break;
 case WM_CAPTURECHANGED:
  if(app->leftSplitDragging){app->leftSplitDragging=false;app->layout();}break;
 case operator_dpi::changedMessage:
  app->rescale(operator_dpi::changedDpi(p));operator_dpi::applySuggestedRect(w,l);app->layout();return 0;
 case WM_ERASEBKGND:return 1;
 case WM_PAINT:{PAINTSTRUCT ps{};auto dc=BeginPaint(w,&ps);app->background(dc);EndPaint(w,&ps);return 0;}
 case WM_DRAWITEM:{
  const auto& d=*reinterpret_cast<const DRAWITEMSTRUCT*>(l);
  if(app->paintButton(d)||app->paintList(d))return TRUE;break;
 }
 case WM_MEASUREITEM:{
  auto& m=*reinterpret_cast<MEASUREITEMSTRUCT*>(l);
  if(m.CtlType==ODT_LISTBOX){
   m.itemHeight=operator_theme::px(m.CtlID==SCHED?37:m.CtlID==PRE||m.CtlID==LIVE?25:26,app->dpi);
   return TRUE;
  }break;
 }
 case WM_CTLCOLORSTATIC:{
  auto dc=reinterpret_cast<HDC>(p);const int id=GetDlgCtrlID(reinterpret_cast<HWND>(l));
  auto color=app->style.highContrast?app->style.text:id==253?operator_theme::rgb(0xA52132):id==252?operator_theme::rgb(0x154DA7):id==250||id==254?app->style.accent:app->style.text;
  SetTextColor(dc,color);SetBkColor(dc,app->style.panel);return reinterpret_cast<LRESULT>(app->panel);
 }
 case WM_NOTIFY:{
  const auto& note=*reinterpret_cast<const NMHDR*>(l);
  if(note.idFrom!=RIGHT_MEDIA||app->galleryUpdating)break;
  if(note.code==LVN_ITEMCHANGED){
   const auto& change=*reinterpret_cast<const NMLISTVIEW*>(l);
   if((change.uChanged&LVIF_STATE)&&((change.uNewState^change.uOldState)&LVIS_SELECTED)){
    if(change.uNewState&LVIS_SELECTED)app->command(RIGHT_MEDIA,LBN_SELCHANGE);
    else EnableWindow(app->get(RIGHT_PREPARE),app->gallerySelection()>=0);
   }
  }else if(note.code==NM_RETURN||(note.code==NM_DBLCLK&&reinterpret_cast<const NMITEMACTIVATE*>(l)->iItem>=0))app->command(RIGHT_PREPARE,0);
  return 0;
 }
 case WM_COMMAND:
  if(LOWORD(p)==App::REMOTE_HP){if(!HIWORD(p)&&!l)app->showRemote();return 0;}
  app->command(LOWORD(p),HIWORD(p));return 0;
 case WM_INITMENUPOPUP:app->configureQueueMenu(reinterpret_cast<HMENU>(p));app->markTransition();break;
 case WM_CTLCOLORLISTBOX:
  SetTextColor(reinterpret_cast<HDC>(p),app->style.text);SetBkColor(reinterpret_cast<HDC>(p),app->style.panel);
  return reinterpret_cast<LRESULT>(app->panel);
 case WM_CONTEXTMENU:
  if(reinterpret_cast<HWND>(p)==app->schedule){
   POINT point{static_cast<short>(LOWORD(l)),static_cast<short>(HIWORD(l))};
   app->showQueueMenu(point);return 0;
  }break;
 case WM_TIMER:
  if(p==App::fadeTimer){app->advanceFade();return 0;}
  app->pollRestore();app->pollScheduleSave();app->pollScheduleFile();app->pollEws();app->pollGallery();app->refresh();return 0;
 case WM_DISPLAYCHANGE:
  app->screens.displayChange(w,app->eng);
  app->refreshTextFade();
  if(app->remoteTool)app->remoteTool->sync();
  return 0;
 case WM_GETMINMAXINFO:{
  RECT minimum{0,0,abw::layout::minWidth(app->dpi),abw::layout::minHeight(app->dpi)};
  AdjustWindowRectEx(&minimum,WS_OVERLAPPEDWINDOW,TRUE,WS_EX_CONTROLPARENT);
  reinterpret_cast<MINMAXINFO*>(l)->ptMinTrackSize={minimum.right-minimum.left,minimum.bottom-minimum.top};return 0;
 }
 case WM_CLOSE:
  if(app->restoreTask.valid()){
   MessageBoxW(w,L"Tunggu sampai pemulihan profil selesai.",L"Pulihkan ke profil baru",MB_OK);
   return 0;
  }
  if(app->scheduleFileTask.valid()){
   MessageBoxW(w,L"Tunggu sampai pembacaan jadwal selesai.",L"Buka file jadwal",MB_OK);return 0;
  }
  if(app->writeScheduleTask.valid()){
   MessageBoxW(w,L"Tunggu sampai penyimpanan file selesai.",L"Simpan file jadwal",MB_OK);
   return 0;
  }break;
 case WM_DESTROY:app->remoteTool.reset();KillTimer(w,App::fadeTimer);KillTimer(w,1);PostQuitMessage(0);return 0;
 }}catch(...){if(m==WM_CREATE)return -1;KillTimer(w,1);
 MessageBoxW(w,L"Operasi gagal. Periksa pustaka atau berkas media.",L"Worship Deck",MB_OK|MB_ICONWARNING);
 SetTimer(w,1,120,nullptr);return 0;}
 return DefWindowProcW(w,m,p,l);
}
std::wstring env(const wchar_t* var){
 auto n=GetEnvironmentVariableW(var,nullptr,0);if(!n)return {};
 std::wstring v(n,L'\0');auto len=GetEnvironmentVariableW(var,v.data(),n);if(!len||len>=n)return {};
 v.resize(len);return v;
}
std::filesystem::path data(){
 auto e=env(L"ABW_DATA_DIR");if(!e.empty())return e;
 auto b=env(L"APPDATA");if(b.empty())throw std::runtime_error("APPDATA");
 return std::filesystem::path(b)/L"id.anggurbaru.worshipdeck.cpp";
}
}
namespace abw {void paintOutput(HDC dc,RECT r,bool stage){if(app)app->paint(dc,r,false,stage,!stage);}}
int WINAPI wWinMain(HINSTANCE inst,HINSTANCE,PWSTR args,int show){
 if(args&&std::wstring(args)==L"--self-test"){
  Engine e;e.prepare({L"sample",L"Sample",{L"One",L"Two"},L"",L"",L"Private"});
  if(!e.goLive())return 1;
  e.previewJump(1);if(e.text()!=L"One")return 2;
  e.next();if(e.text()!=L"Two")return 3;
  e.disconnect();return e.goLive()?4:0;
 }
 try{
  operator_dpi::optInBeforeWindows();App state;state.activeLibraryRoot=std::filesystem::absolute(data()).lexically_normal();
  state.lib=std::make_unique<Library>((state.activeLibraryRoot/L"library.db").wstring());state.fadeSetting=transition::loadSetting(state.activeLibraryRoot);app=&state;
  WNDCLASSW wc{};wc.style=CS_DBLCLKS;wc.hInstance=inst;wc.lpfnWndProc=window;wc.lpszClassName=L"ABWWorshipDeckCPP";
  wc.hCursor=LoadCursorW(nullptr,IDC_ARROW);wc.hbrBackground=GetSysColorBrush(COLOR_BTNFACE);
  wc.hIcon=LoadIconW(inst,MAKEINTRESOURCEW(1));
  if(!RegisterClassW(&wc))return 5;
  wc.lpfnWndProc=canvas;wc.lpszClassName=L"ABWCanvas";wc.hbrBackground=nullptr;if(!RegisterClassW(&wc))return 6;
  auto w=CreateWindowExW(WS_EX_CONTROLPARENT,L"ABWWorshipDeckCPP",L"Anggur Baru Worship Deck",
    WS_OVERLAPPEDWINDOW|WS_CLIPCHILDREN,CW_USEDEFAULT,CW_USEDEFAULT,operator_dpi::scale(1120,operator_dpi::windowDpi(nullptr)),operator_dpi::scale(720,operator_dpi::windowDpi(nullptr)),nullptr,nullptr,inst,nullptr);
  if(!w)return 7;
  ShowWindow(w,show);app->refresh();MSG msg{};
  while(GetMessageW(&msg,nullptr,0,0)>0){
   if(app->remoteTool&&app->remoteTool->pretranslate(msg))continue;
   if(msg.message==WM_SYSKEYDOWN&&msg.hwnd==app->schedule&&
      (static_cast<ULONG_PTR>(msg.lParam)&(1u<<29))&&(msg.wParam==VK_UP||msg.wParam==VK_DOWN)){
    SendMessageW(w,WM_COMMAND,msg.wParam==VK_UP?QUEUE_UP:QUEUE_DOWN,0);continue;
   }
   if(msg.message==WM_KEYDOWN&&GetAncestor(msg.hwnd,GA_ROOT)==w){
    using operator_shortcuts::Action;
    const auto shortcut=operator_shortcuts::classify(static_cast<unsigned>(msg.wParam),
      GetKeyState(VK_CONTROL)<0,GetKeyState(VK_SHIFT)<0,GetKeyState(VK_MENU)<0,
      app->eng.live.has_value(),!app->queue.empty());
    if(shortcut!=Action::None){
     // Consume autorepeat without toggling a safety override back off.
     if(!(static_cast<ULONG_PTR>(msg.lParam)&(1u<<30))){
      const auto command=shortcut==Action::Black?BLACK:shortcut==Action::Clear?CLEAR:shortcut==Action::Logo?LOGO:SAVE;
      SendMessageW(w,WM_COMMAND,command,0);
     }
     continue;
    }
    if(msg.hwnd==app->query&&msg.wParam==VK_RETURN){SendMessageW(w,WM_COMMAND,FIND,0);continue;}
    int id=msg.wParam==VK_F5?GO:msg.wParam==VK_F6?STOP:msg.wParam==VK_F7?AUDIENCE:msg.wParam==VK_F8?STAGE:0;
    if(msg.wParam==VK_ESCAPE&&app->screens.stageOpen())id=STAGE;
    if(msg.wParam==VK_PRIOR||msg.wParam==VK_NEXT){
     wchar_t classname[64]{};GetClassNameW(msg.hwnd,classname,64);
     if(msg.hwnd!=app->schedule&&msg.hwnd!=app->preview&&msg.hwnd!=app->resource&&msg.hwnd!=app->rightList&&lstrcmpiW(classname,L"Edit")&&lstrcmpiW(classname,L"ComboBox"))
      id=msg.wParam==VK_PRIOR?LIVE_ITEM_PREV:LIVE_ITEM_NEXT;
    }
    if(id){SendMessageW(w,WM_COMMAND,id,0);continue;}
   }
   if(!IsDialogMessageW(w,&msg)){TranslateMessage(&msg);DispatchMessageW(&msg);}
  }
  app=nullptr;return static_cast<int>(msg.wParam);
 }catch(...){MessageBoxW(nullptr,L"Pustaka tidak dapat dibuka. Data versi lama tidak diubah.",L"Anggur Baru Worship Deck",MB_OK|MB_ICONERROR);return 8;}
}













