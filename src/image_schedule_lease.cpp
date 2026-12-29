#include "image_schedule_lease.hpp"
#include <windows.h>
#include <objbase.h>
#include <aclapi.h>
#include <sddl.h>
#include <algorithm>
#include <array>
#include <memory>
#include <stdexcept>
#include <utility>

namespace abw {
namespace {
using namespace std;
namespace fs=filesystem;
void need(bool value,const char* error){if(!value)throw runtime_error(error);}
constexpr size_t capCount=128,capBytes=32u<<20;
struct Handle {
    HANDLE h=INVALID_HANDLE_VALUE;
    explicit Handle(HANDLE x=INVALID_HANDLE_VALUE):h(x){}
    ~Handle(){close();}
    Handle(const Handle&)=delete;
    Handle(Handle&& other) noexcept:h(exchange(other.h,INVALID_HANDLE_VALUE)){}
    Handle& operator=(Handle&& other) noexcept{
        if(this!=&other){close();h=exchange(other.h,INVALID_HANDLE_VALUE);}
        return *this;
    }
    void close()noexcept{if(h!=INVALID_HANDLE_VALUE){CloseHandle(h);h=INVALID_HANDLE_VALUE;}}
    explicit operator bool()const{return h!=INVALID_HANDLE_VALUE;}
};
struct Id {
    DWORD volume=0,hi=0,lo=0;
    bool operator==(const Id& other)const{return volume==other.volume&&hi==other.hi&&lo==other.lo;}
};
Id identity(HANDLE h,bool directory){
    BY_HANDLE_FILE_INFORMATION info{};
    need(h!=INVALID_HANDLE_VALUE&&GetFileInformationByHandle(h,&info)&&
         ((info.dwFileAttributes&FILE_ATTRIBUTE_DIRECTORY)!=0)==directory&&
         !(info.dwFileAttributes&FILE_ATTRIBUTE_REPARSE_POINT)&&
         (directory||info.nNumberOfLinks==1),"Folder atau berkas gambar bukan objek lokal biasa.");
    return {info.dwVolumeSerialNumber,info.nFileIndexHigh,info.nFileIndexLow};
}
void dropOwnedPath(const fs::path& path,const Id& expected,bool directory)noexcept{
    Handle h(CreateFileW(path.c_str(),DELETE|FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ|FILE_SHARE_WRITE|FILE_SHARE_DELETE,nullptr,OPEN_EXISTING,
        FILE_FLAG_OPEN_REPARSE_POINT|(directory?FILE_FLAG_BACKUP_SEMANTICS:0),nullptr));
    if(!h)return;
    try{
        if(!(identity(h.h,directory)==expected))return;
        FILE_DISPOSITION_INFO remove{TRUE};
        SetFileInformationByHandle(h.h,FileDispositionInfo,&remove,sizeof remove);
    }catch(...){}
}
Handle pinDirectory(const fs::path& path){
    Handle h(CreateFileW(path.c_str(),READ_CONTROL|FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ|FILE_SHARE_WRITE,nullptr,OPEN_EXISTING,
        FILE_FLAG_BACKUP_SEMANTICS|FILE_FLAG_OPEN_REPARSE_POINT,nullptr));
    identity(h.h,true);
    return h;
}
wstring currentSid(vector<unsigned char>& raw){
    HANDLE token=nullptr;
    need(OpenProcessToken(GetCurrentProcess(),TOKEN_QUERY,&token),"Identitas Windows tidak tersedia.");
    Handle tokenHandle(token);
    DWORD n=0;
    GetTokenInformation(token,TokenUser,nullptr,0,&n);
    need(n>0&&n<65536,"Identitas Windows tidak tersedia.");
    raw.resize(n);
    need(GetTokenInformation(token,TokenUser,raw.data(),n,&n),"Identitas Windows tidak dapat dibaca.");
    wchar_t* text=nullptr;
    need(ConvertSidToStringSidW(reinterpret_cast<TOKEN_USER*>(raw.data())->User.Sid,&text),"SID Windows tidak dapat dibaca.");
    unique_ptr<wchar_t,decltype(&LocalFree)> hold(text,LocalFree);
    return text;
}
void assertOwner(HANDLE folder,PSID current){
    PSECURITY_DESCRIPTOR sd=nullptr;PSID owner=nullptr;
    const auto rc=GetSecurityInfo(folder,SE_FILE_OBJECT,OWNER_SECURITY_INFORMATION,&owner,nullptr,nullptr,nullptr,&sd);
    unique_ptr<void,decltype(&LocalFree)> allocated(sd,LocalFree);
    need(rc==ERROR_SUCCESS&&owner&&EqualSid(owner,current),"Folder cache harus dimiliki akun Windows ini.");
}
vector<Handle> pinParents(const fs::path& parent){
    const auto drive=parent.root_name().native();
    need(parent.is_absolute()&&drive.size()==2&&drive[1]==L':'&&GetDriveTypeW(parent.root_path().c_str())==DRIVE_FIXED,
         "Pilih folder cache lokal milik akun ini.");
    vector<Handle> out;
    auto prefix=parent.root_path();
    for(const auto& component:parent.relative_path()){
        const auto& c=component.native();
        need(!c.empty()&&c!=L"."&&c!=L".."&&c.back()!=L' '&&c.back()!=L'.'&&c.find(L':')==wstring::npos,
             "Jalur folder cache tidak aman.");
        prefix/=component;
        out.push_back(pinDirectory(prefix));
    }
    need(!out.empty(),"Folder cache bukan root drive.");
    return out;
}
wstring folderName(){
    GUID id{};wchar_t text[40]{};
    need(SUCCEEDED(CoCreateGuid(&id))&&StringFromGUID2(id,text,40)==39,"Nama cache gambar tidak dapat dibuat.");
    return L"ABW-PNG-"+wstring(text+1,36);
}
void writeAll(HANDLE h,const vector<unsigned char>& data){
    size_t i=0;
    while(i<data.size()){
        DWORD n=0,want=static_cast<DWORD>(min<size_t>(data.size()-i,64u<<10));
        need(WriteFile(h,data.data()+i,want,&n,nullptr)&&n==want,"Cache gambar tidak dapat ditulis.");
        i+=n;
    }
    need(FlushFileBuffers(h),"Cache gambar tidak dapat disimpan.");
}
void verifyLockedBytes(HANDLE h,const vector<unsigned char>& bytes){
    array<unsigned char,65536> chunk{};
    size_t i=0;
    while(i<bytes.size()){
        DWORD n=0,want=static_cast<DWORD>(min<size_t>(bytes.size()-i,chunk.size()));
        need(ReadFile(h,chunk.data(),want,&n,nullptr)&&n==want&&
             equal(chunk.data(),chunk.data()+n,bytes.data()+i),"Berkas cache berubah sebelum dikunci.");
        i+=n;
    }
    DWORD n=0;
    need(ReadFile(h,chunk.data(),1,&n,nullptr)&&n==0,"Ukuran berkas cache berubah sebelum dikunci.");
}
struct Record{
    fs::path path;
    Id id;
    Handle read;
    vector<unsigned char> bytes;
};
}
class ScheduleImageLease {
public:
    vector<Handle> parents;
    fs::path directory;
    Id directoryId;
    Handle directoryPin;
    bool directoryKnown=false;
    vector<Record> files;
    ~ScheduleImageLease(){
        for(auto& file:files){
            file.read.close();
            dropOwnedPath(file.path,file.id,false);
        }
        directoryPin.close();
        if(directoryKnown)dropOwnedPath(directory,directoryId,true);
    }
};
MaterializedImageSchedule materializeScheduleImages(ImageScheduleFile data,const fs::path& privateCacheParent){
    need(data.images.size()<=capCount,"Terlalu banyak gambar jadwal.");
    vector<bool> seen(data.schedule.items.size(),false);
    size_t total=0;
    for(const auto& item:data.schedule.items)
        need(item.media.empty()&&item.background.empty(),"Jadwal menyertakan jalur luar, bukan gambar paket.");
    for(const auto& i:data.images){
        need(i.itemIndex<seen.size()&&!seen[i.itemIndex]&&data.schedule.items[i.itemIndex].kind==ItemKind::Media&&data.schedule.items[i.itemIndex].slides.empty()&&
             i.png.size()<=capBytes-total,"Posisi atau ukuran gambar paket tidak sah.");
        verifyScheduleImagePng(i.png);
        seen[i.itemIndex]=true;total+=i.png.size();
    }
    if(data.images.empty())return {move(data.schedule),{}};
    auto owner=make_shared<ScheduleImageLease>();
    owner->files.reserve(data.images.size());
    owner->parents=pinParents(privateCacheParent);
    vector<unsigned char> rawSid;
    const auto sidText=currentSid(rawSid);
    auto* sid=reinterpret_cast<TOKEN_USER*>(rawSid.data())->User.Sid;
    assertOwner(owner->parents.back().h,sid);
    const auto acl=L"O:"+sidText+L"D:P(A;OICI;FA;;;"+sidText+L")(A;OICI;FA;;;SY)";
    PSECURITY_DESCRIPTOR descriptor=nullptr;
    need(ConvertStringSecurityDescriptorToSecurityDescriptorW(acl.c_str(),SDDL_REVISION_1,&descriptor,nullptr),
         "Hak akses cache tidak dapat dibuat.");
    unique_ptr<void,decltype(&LocalFree)> aclGuard(descriptor,LocalFree);
    SECURITY_ATTRIBUTES attributes{sizeof attributes,descriptor,FALSE};
    owner->directory=privateCacheParent/folderName();
    need(owner->directory.native().size()<210,"Jalur cache gambar terlalu panjang untuk Windows 7.");
    need(CreateDirectoryW(owner->directory.c_str(),&attributes),"Cache privat gambar tidak dapat dibuat.");
    owner->directoryPin=pinDirectory(owner->directory);
    owner->directoryId=identity(owner->directoryPin.h,true);
    owner->directoryKnown=true;
    assertOwner(owner->directoryPin.h,sid);
    size_t ix=0;
    for(auto& image:data.images){
        const auto p=owner->directory/(L"image-"+to_wstring(++ix)+L".png");
        // Keep an intermediate read handle without delete-sharing across the write/read handoff.
        Handle writer(CreateFileW(p.c_str(),GENERIC_WRITE|FILE_READ_ATTRIBUTES,FILE_SHARE_READ,nullptr,
            CREATE_NEW,FILE_ATTRIBUTE_NORMAL|FILE_FLAG_OPEN_REPARSE_POINT,nullptr));
        const auto id=identity(writer.h,false);
        owner->files.push_back({p,id,Handle(),move(image.png)});
        auto& record=owner->files.back();
        writeAll(writer.h,record.bytes);
        Handle bridge(CreateFileW(p.c_str(),GENERIC_READ,FILE_SHARE_READ|FILE_SHARE_WRITE,nullptr,
            OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr));
        need(identity(bridge.h,false)==id,"Berkas cache diganti sebelum diterbitkan.");
        writer.close();
        Handle finalRead(CreateFileW(p.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,
            OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT,nullptr));
        need(identity(finalRead.h,false)==id,"Berkas cache diganti sebelum diterbitkan.");
        verifyLockedBytes(finalRead.h,record.bytes);
        record.read=move(finalRead);
        auto& item=data.schedule.items[image.itemIndex];
        item.media=p.wstring();
        item.imageOwner=owner;
    }
    return {move(data.schedule),move(owner)};
}
ImageScheduleFile prepareOwnedImageSchedule(const wstring& title,const vector<Item>& queue,
    const vector<ScheduleImageOwner>& owners){
    ImageScheduleFile exportable;
    exportable.schedule.title=title;
    exportable.schedule.items=queue;
    size_t total=0;
    for(size_t i=0;i<queue.size();++i){
        const auto& item=queue[i];
        need(item.background.empty(),"Save As gambar belum mendukung latar.");
        if(item.media.empty()){
            need(!item.imageOwner&&item.kind!=ItemKind::Media,
                 "Item gambar kehilangan file paketnya. Jadwal belum disimpan.");
            continue;
        }
        need(item.kind==ItemKind::Media&&item.slides.empty(),"Gambar paket harus merupakan item media terpisah.");
        const vector<unsigned char>* verified=nullptr;
        const auto match=[&](const ScheduleImageOwner& owner){
            if(!owner)return;
            for(const auto& record:owner->files){
                if(record.path.native()==item.media&&record.read){verified=&record.bytes;break;}
            }
        };
        match(item.imageOwner);
        for(const auto& owner:owners){if(verified)break;match(owner);}
        need(verified&&exportable.images.size()<capCount&&verified->size()<=capBytes-total,
             "Jadwal merujuk media di luar cache yang terverifikasi; tidak ada file yang disimpan.");
        exportable.images.push_back({i,*verified});
        exportable.schedule.items[i].media.clear();
        exportable.schedule.items[i].imageOwner.reset();
        total+=verified->size();
    }
    return exportable;
}
}
