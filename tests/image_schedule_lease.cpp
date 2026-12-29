#include "image_schedule_lease.hpp"
#include "live_queue.hpp"
#include <windows.h>
#include <sddl.h>
#include <aclapi.h>
#include <fstream>
#include <iostream>
#include <stdexcept>
namespace fs=std::filesystem;
void check(bool b){if(!b)throw std::runtime_error("Owned PNG materialization regression");}
template<class F> void reject(F f){
    try{f();}catch(const std::exception&){return;}
    throw std::runtime_error("Unsafe operation accepted");
}
std::vector<unsigned char> bytes(const fs::path& file){
    std::ifstream reader(file,std::ios::binary);
    check(bool(reader));
    return {std::istreambuf_iterator<char>(reader),{}};
}
void checkProtectedAcl(const fs::path& folder){
    PSECURITY_DESCRIPTOR descriptor=nullptr;PACL acl=nullptr;
    const auto rc=GetNamedSecurityInfoW(const_cast<wchar_t*>(folder.c_str()),SE_FILE_OBJECT,DACL_SECURITY_INFORMATION,
         nullptr,nullptr,&acl,nullptr,&descriptor);
    std::unique_ptr<void,decltype(&LocalFree)> allocation(descriptor,LocalFree);
    SECURITY_DESCRIPTOR_CONTROL control{};
    DWORD revision=0;
    check(rc==ERROR_SUCCESS&&acl&&GetSecurityDescriptorControl(descriptor,&control,&revision)&&
          (control&SE_DACL_PROTECTED)&&acl->AceCount==2);
}
int wmain(int argc,wchar_t** argv){
    if(argc!=3)return 2;
    try{
        const fs::path source=fs::canonical(argv[1]), workspace=fs::canonical(argv[2]);
        auto packed=abw::readImageScheduleFile(source);
        auto corrupt=packed;
        corrupt.images.front().png.front()=0;
        const auto profiles=workspace/L"lease-parent";
        fs::create_directory(profiles);
        reject([&]{abw::materializeScheduleImages(corrupt,profiles);});
        auto external=packed;
        external.schedule.items[0].media=L"C:\\must-not-open.png";
        reject([&]{abw::materializeScheduleImages(external,profiles);});
        check(fs::is_empty(profiles));
        reject([&]{abw::materializeScheduleImages(packed,profiles/L"..");});
        reject([&]{abw::materializeScheduleImages(packed,workspace/L"does-not-exist");});
        const auto junction=workspace/L"lease-junction";
        if(fs::exists(junction)){
            reject([&]{abw::materializeScheduleImages(packed,junction);});
            std::cout<<"Reparse-parent negative exercised.\n";
        }
        auto opened=abw::materializeScheduleImages(packed,profiles);
        auto other=abw::materializeScheduleImages(packed,profiles);
        const fs::path imagePath(opened.schedule.items[1].media), duplicatePath(other.schedule.items[1].media);
        check(imagePath.parent_path()!=duplicatePath.parent_path()&&imagePath.filename()==L"image-1.png");
        checkProtectedAcl(imagePath.parent_path());
        check(bytes(imagePath)==packed.images[0].png);
        // Simulate WIC's named reader; concurrent write and delete must fail with lease alive.
        HANDLE viewer=CreateFileW(imagePath.c_str(),GENERIC_READ,FILE_SHARE_READ,nullptr,OPEN_EXISTING,0,nullptr);
        check(viewer!=INVALID_HANDLE_VALUE);
        check(CreateFileW(imagePath.c_str(),GENERIC_WRITE,FILE_SHARE_READ,nullptr,OPEN_EXISTING,0,nullptr)==INVALID_HANDLE_VALUE);
        check(DeleteFileW(imagePath.c_str())==0);
        CloseHandle(viewer);
        check(opened.schedule.items[1].kind==abw::ItemKind::Media&&opened.schedule.items[1].imageOwner&&
              opened.schedule.items[1].queueToken==0);
        auto queue=opened.schedule.items;
        std::swap(queue[0],queue[1]);
        queue.push_back(queue.front());
        queue[2].kind=abw::ItemKind::Scripture;
        queue[2].title=L"Yohanes 3:16";
        queue[2].editionCode=L"TB";
        queue[2].editionName=L"Terjemahan Baru";
        queue[2].queueToken=984;
        auto exportable=abw::prepareOwnedImageSchedule(L"Reordered",queue,{});
        check(exportable.images.size()==2&&exportable.images[0].itemIndex==0&&exportable.images[1].itemIndex==3);
        check(exportable.images[1].png==packed.images[0].png&&exportable.schedule.items[0].media.empty());
        const auto dest=workspace/(imagePath.parent_path().filename().wstring()+L".abw");
        abw::saveImageScheduleFile(dest,exportable);
        const auto roundtrip=abw::readImageScheduleFile(dest);
        check(roundtrip.images.size()==2&&roundtrip.images[1].png==packed.images[0].png);
        check(roundtrip.schedule.items[2].kind==abw::ItemKind::Scripture&&
              roundtrip.schedule.items[2].editionCode==L"TB"&&roundtrip.schedule.items[2].editionName==L"Terjemahan Baru"&&
              roundtrip.schedule.items[2].queueToken==0&&
              roundtrip.schedule.items[0].kind==abw::ItemKind::Media);
        queue.front().media=source.wstring();
        reject([&]{abw::prepareOwnedImageSchedule(L"External",queue,{opened.owner,other.owner});});
        auto disowned=opened.schedule.items;
        disowned[1].imageOwner.reset();
        reject([&]{abw::prepareOwnedImageSchedule(L"Missing owner",disowned,{other.owner});});
        queue.clear();
        auto keep=opened.owner;
        opened.owner.reset();
        opened.schedule.items.clear();
        check(fs::exists(imagePath));
        keep.reset();
        check(!fs::exists(imagePath)&&!fs::exists(imagePath.parent_path())&&fs::exists(duplicatePath));
        other.owner.reset();
        other.schedule.items.clear();
        check(!fs::exists(duplicatePath)&&fs::is_empty(profiles));
        {
            auto tracked=abw::materializeScheduleImages(packed,profiles);
            fs::path livePath=tracked.schedule.items[1].media;
            abw::LiveQueue nav;
            abw::Engine engine;
            std::vector<abw::Item> current;
            nav.append(current,std::move(tracked.schedule.items[1]));
            tracked={};
            check(nav.duplicate(current,0).has_value()&&current[0].queueToken!=current[1].queueToken);
            engine.prepare(current.front());
            check(nav.goLive(engine,current)==abw::LiveQueueResult::Changed);
            // Represents a decoder's immutable Request copy even after renderer replacement.
            std::shared_ptr<const void> decoder=engine.live->imageOwner;
            nav.replace(engine,current,{},true);
            check(current.empty()&&fs::exists(livePath)&&engine.live->imageOwner);
            check(nav.move(engine,current,abw::LiveItemStep::Next)==abw::LiveQueueResult::Changed);
            engine.stop();
            engine.clearPreview();
            nav.replace(engine,current,{},true); // Clear pinned old schedule now there is no live item.
            check(fs::exists(livePath));
            decoder.reset();
            check(!fs::exists(livePath));
        }
        std::cout<<"Owned PNG leases, guarded reads, exact provenance, reorder/duplicate Save As and identity cleanup passed.\n";
    }catch(const std::exception& error){std::cerr<<error.what()<<'\n';return 1;}
}
