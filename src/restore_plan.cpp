#include "restore_plan.hpp"
#include <windows.h>
#include <stdexcept>

namespace abw {
namespace {
namespace fs=std::filesystem;
void need(bool condition,const char* error){
    if(!condition)throw std::runtime_error(error);
}
bool same(const std::wstring& a,const std::wstring& b){
    return CompareStringOrdinal(a.c_str(),static_cast<int>(a.size()),b.c_str(),static_cast<int>(b.size()),TRUE)==CSTR_EQUAL;
}
bool contains(const fs::path& root,const fs::path& candidate){
    auto it=candidate.begin();
    for(const auto& component:root){
        if(it==candidate.end()||!same(component.native(),it->native()))return false;
        ++it;
    }
    return true;
}
fs::path localPath(const fs::path& p){
    const auto drive=p.root_name().native();
    need(p.is_absolute()&&drive.size()==2&&drive[1]==L':'&&
        ((drive[0]>=L'A'&&drive[0]<=L'Z')||(drive[0]>=L'a'&&drive[0]<=L'z')),
        "Gunakan path lengkap pada drive lokal, bukan drive jaringan atau path relatif.");
    for(const auto& part:p.relative_path()){
        const auto& s=part.native();
        need(s!=L"."&&s!=L".."&&!s.empty()&&s.back()!=L'.'&&s.back()!=L' '&&s.find(L':')==std::wstring::npos,
             "Path profil memuat komponen yang tidak aman.");
    }
    const auto rootType=GetDriveTypeW(p.root_path().c_str());
    need(rootType==DRIVE_FIXED||rootType==DRIVE_REMOVABLE,"Lokasi profil harus di penyimpanan lokal.");
    return p.lexically_normal();
}
DWORD attrs(const fs::path& p){
    DWORD value=GetFileAttributesW(p.c_str());
    if(value!=INVALID_FILE_ATTRIBUTES)return value;
    DWORD error=GetLastError();
    need(error==ERROR_FILE_NOT_FOUND||error==ERROR_PATH_NOT_FOUND,"Status lokasi profil tidak dapat diverifikasi.");
    return value;
}
fs::path realParent(const fs::path& raw){
    auto path=localPath(raw);
    // Do not follow Windows symlinks, mount points, junctions, or other reparse objects.
    fs::path prefix=path.root_path();
    for(const auto& part:path.relative_path()){
        prefix/=part;
        const auto mode=attrs(prefix);
        need(mode!=INVALID_FILE_ATTRIBUTES&&(mode&FILE_ATTRIBUTE_DIRECTORY)&&!(mode&FILE_ATTRIBUTE_REPARSE_POINT),
            "Folder induk harus sudah ada dan tidak boleh melewati tautan atau junction.");
    }
    return localPath(fs::canonical(path));
}
bool goodName(const std::wstring& name){
    if(name.empty()||name.size()>64)return false;
    for(wchar_t c:name)
        if(!(c>=L'A'&&c<=L'Z')&&!(c>=L'a'&&c<=L'z')&&!(c>=L'0'&&c<=L'9')&&c!=L'-'&&c!=L'_')return false;
    if(same(name,L"CON")||same(name,L"PRN")||same(name,L"AUX")||same(name,L"NUL"))return false;
    if(name.size()==4&&(same(name.substr(0,3),L"COM")||same(name.substr(0,3),L"LPT"))&&
        name[3]>=L'1'&&name[3]<=L'9')return false;
    return true;
}
void ensureNoProtectedOverlap(const fs::path& proposed,const std::vector<fs::path>& protectedRoots){
    need(!protectedRoots.empty(),"Sebutkan semua lokasi pustaka aktif yang harus dilindungi.");
    for(const auto& raw:protectedRoots){
        const auto original=localPath(raw);
        const auto resolved=localPath(fs::weakly_canonical(original));
        for(const auto& p:{original,resolved})
            need(!contains(p,proposed)&&!contains(proposed,p),"Profil baru tumpang tindih dengan lokasi pustaka aktif.");
    }
}
}
fs::path validateManagedRestoreParent(const fs::path& roamingRoot,const std::wstring& profileName,const std::vector<fs::path>& protectedRoots){
    const auto verifiedBase=realParent(roamingRoot);
    const auto target=verifiedBase/L"id.anggurbaru.worshipdeck.restored";
    need(goodName(profileName)&&(target/profileName).native().size()<200,
         "Nama atau path profil baru tidak valid untuk Windows 7.");
    ensureNoProtectedOverlap(target,protectedRoots);
    auto a=attrs(target);
    need(a==INVALID_FILE_ATTRIBUTES||((a&FILE_ATTRIBUTE_DIRECTORY)&&!(a&FILE_ATTRIBUTE_REPARSE_POINT)),
        "Folder khusus pemulihan tidak aman atau bukan direktori.");
    return target;
}
RestorePlan planLegacyRestoreVerified(BackupInspection inspection,const fs::path& isolatedParent,
    const std::wstring& newProfileName,const std::vector<fs::path>& protectedRoots,std::int64_t cxxSchema){
    need(!protectedRoots.empty(),"Sebutkan semua lokasi pustaka aktif yang harus dilindungi.");
    need(goodName(newProfileName),"Nama profil baru harus 1–64 karakter: huruf, angka, tanda - atau _.");
    need(cxxSchema==2,"Versi schema target untuk migrasi belum dikenal.");
    const auto parent=realParent(isolatedParent);
    const auto target=parent/newProfileName;
    need(target.native().size()<200,"Path profil baru terlalu panjang untuk Windows 7.");
    need(attrs(target)==INVALID_FILE_ATTRIBUTES,"Nama profil sudah dipakai. Pilih nama baru.");
    ensureNoProtectedOverlap(target,protectedRoots);
    RestorePlan plan;
    plan.proposedProfile=target;
    plan.archive=std::move(inspection);
    need(plan.archive.appSchemaVersion==1||plan.archive.appSchemaVersion==2,
         "Schema backup tidak tersedia untuk migrasi ke profil baru.");
    plan.migrationRequired=plan.archive.appSchemaVersion<cxxSchema;
    // Entry report does not include the database bytes separately. Bound overhead using
    // the total verified bytes conservatively for extracted data + SQLite migration/WAL.
    plan.conservativeRequiredBytes=plan.archive.bytesVerified*3+(std::uint64_t{64}<<20);
    plan.availableBytes=fs::space(parent).available;
    need(plan.availableBytes>=plan.conservativeRequiredBytes,"Ruang penyimpanan untuk profil baru belum cukup.");
    plan.status=plan.archive.databaseIntegrityChecked?RestorePlanStatus::VerifiedArchiveCandidate:
        RestorePlanStatus::NeedsOfflineDatabaseCheck;
    return plan;
}
RestorePlan planLegacyRestore(const fs::path& backup,const fs::path& isolatedParent,
    const std::wstring& newProfileName,const std::vector<fs::path>& protectedRoots,std::int64_t cxxSchema){
    return planLegacyRestoreVerified(inspectLegacyBackup(backup,cxxSchema),isolatedParent,newProfileName,protectedRoots,cxxSchema);
}
}