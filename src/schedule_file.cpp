#include "schedule_file.hpp"
#include "miniz.h"
#include "sqlite3.h"
#include <windows.h>
#include <objbase.h>
#include <cstdio>
#include <share.h>
#include <cstdlib>
#include <memory>
#include <bcrypt.h>
#include <array>
#include <map>
#include <cstring>
#include <set>
#include <stdexcept>

namespace abw {
namespace {
using namespace std;
void need(bool ok,const char* error){if(!ok)throw runtime_error(error);}
constexpr uint64_t archiveCap=uint64_t{4}<<30;
constexpr size_t zipCap=size_t{32}<<20;
void* allocation(void*,size_t n,size_t size){return size&&n>zipCap/size?nullptr:malloc(n*size);}
void* resizeAllocation(void*,void* p,size_t n,size_t size){return size&&n>zipCap/size?nullptr:realloc(p,n*size);}
void releaseAllocation(void*,void* p){free(p);}
struct Zip {
    unique_ptr<FILE,decltype(&fclose)> file{nullptr,&fclose};
    mz_zip_archive zip{};
    explicit Zip(const filesystem::path& path):file(_wfsopen(path.c_str(),L"rb",_SH_DENYWR),&fclose){
        need(bool(file), "Berkas jadwal tidak dapat dibuka.");
        zip.m_pAlloc=allocation;zip.m_pRealloc=resizeAllocation;zip.m_pFree=releaseAllocation;
        need(mz_zip_reader_init_cfile(&zip,file.get(),0,0),"Berkas ABW bukan arsip ZIP yang valid.");
        if(mz_zip_get_archive_size(&zip)>archiveCap){
            mz_zip_reader_end(&zip);throw runtime_error("Berkas jadwal terlalu besar.");
        }
    }
    ~Zip(){mz_zip_reader_end(&zip);}
    string raw(unsigned index,mz_uint64 limit){
        mz_zip_archive_file_stat s{};
        need(mz_zip_reader_file_stat(&zip,index,&s)&&s.m_uncomp_size&&s.m_uncomp_size<=limit,
             "Dokumen jadwal terlalu besar atau kosong.");
        string out(static_cast<size_t>(s.m_uncomp_size),'\0');
        need(mz_zip_reader_extract_to_mem(&zip,index,out.data(),out.size(),0),
             "Dokumen jadwal rusak di dalam arsip.");
        return out;
    }
    string text(unsigned index,mz_uint64 limit){
        auto out=raw(index,limit);
        need(MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,out.data(),static_cast<int>(out.size()),nullptr,0)>0,
            "Teks jadwal bukan UTF-8 yang valid.");
        return out;
    }
};
bool pathSafe(const string& name){
    if(name.empty()||name.find_first_of("\\:")!=string::npos)return false;
    for(unsigned char c:name)if(c<32||c==127)return false;
    size_t start=0;
    while(start<=name.size()){
        const auto slash=name.find('/',start);
        const auto part=name.substr(start,slash==string::npos?string::npos:slash-start);
        if(part.empty()||part=="."||part=="..")return false;
        if(slash==string::npos)break;
        start=slash+1;
    }
    return true;
}
struct Db {
    unique_ptr<sqlite3,decltype(&sqlite3_close_v2)> ptr{nullptr,&sqlite3_close_v2};
    Db(){
        sqlite3* raw=nullptr;
        const auto stat=sqlite3_open(":memory:",&raw);
        ptr.reset(raw);need(stat==SQLITE_OK,"Pembaca jadwal tidak dapat dimulai.");
    }
    sqlite3* get(){return ptr.get();}
};
struct Query {
    unique_ptr<sqlite3_stmt,decltype(&sqlite3_finalize)> ptr{nullptr,&sqlite3_finalize};
    Query(Db& db,const char* sql){
        sqlite3_stmt* raw=nullptr;
        const int status=sqlite3_prepare_v2(db.get(),sql,-1,&raw,nullptr);
        ptr.reset(raw);need(status==SQLITE_OK,"Dokumen jadwal tidak valid.");
    }
    void bind(const string& text){
        need(sqlite3_bind_text(ptr.get(),1,text.data(),static_cast<int>(text.size()),SQLITE_STATIC)==SQLITE_OK,
             "Dokumen jadwal tidak dapat dibaca.");
    }
    bool row(){
        const int r=sqlite3_step(ptr.get());
        need(r==SQLITE_ROW||r==SQLITE_DONE,"JSON jadwal tidak valid.");return r==SQLITE_ROW;
    }
    wstring text(int i,size_t limit){
        need(sqlite3_column_type(ptr.get(),i)==SQLITE_TEXT,"Kolom teks jadwal tidak valid.");
        const auto* p=static_cast<const wchar_t*>(sqlite3_column_text16(ptr.get(),i));
        const size_t len=sqlite3_column_bytes16(ptr.get(),i)/sizeof(wchar_t);
        need(p&&len<=limit,"Teks jadwal terlalu panjang.");
        wstring out(p,len);
        need(out.find(L'\0')==wstring::npos,"Teks jadwal memuat karakter NUL.");
        return out;
    }
    string utf8(int i){
        need(sqlite3_column_type(ptr.get(),i)==SQLITE_TEXT,"Item jadwal bukan objek JSON.");
        const auto* p=reinterpret_cast<const char*>(sqlite3_column_text(ptr.get(),i));
        need(p!=nullptr,"Item jadwal kosong.");
        return string(p,sqlite3_column_bytes(ptr.get(),i));
    }
    sqlite3_int64 number(int i){
        need(sqlite3_column_type(ptr.get(),i)==SQLITE_INTEGER,"Kolom angka jadwal tidak valid.");
        return sqlite3_column_int64(ptr.get(),i);
    }
};

constexpr size_t maxPng=8u<<20, maxTotalPng=32u<<20, maxImages=128;
string sha256(const unsigned char* bytes,size_t length){
    struct Hash {
        BCRYPT_ALG_HANDLE alg{};BCRYPT_HASH_HANDLE hash{};
        vector<unsigned char> work;
        ~Hash(){if(hash)BCryptDestroyHash(hash);if(alg)BCryptCloseAlgorithmProvider(alg,0);}
    } h;
    DWORD n=0,count=0;
    array<unsigned char,32> out{};
    need(BCryptOpenAlgorithmProvider(&h.alg,BCRYPT_SHA256_ALGORITHM,nullptr,0)>=0&&
         BCryptGetProperty(h.alg,BCRYPT_OBJECT_LENGTH,reinterpret_cast<PUCHAR>(&n),sizeof(n),&count,0)>=0,
         "SHA-256 gambar tidak dapat diperiksa.");
    h.work.resize(n);
    need(BCryptCreateHash(h.alg,&h.hash,h.work.data(),n,nullptr,0,0)>=0&&
         BCryptHashData(h.hash,const_cast<unsigned char*>(bytes),static_cast<ULONG>(length),0)>=0&&
         BCryptFinishHash(h.hash,out.data(),static_cast<ULONG>(out.size()),0)>=0,
         "SHA-256 gambar tidak dapat diperiksa.");
    string hex;const char* digits="0123456789abcdef";
    for(auto b:out){hex+=digits[b>>4];hex+=digits[b&15];}
    return hex;
}
uint32_t be32(const unsigned char* p){
    return (uint32_t(p[0])<<24)|(uint32_t(p[1])<<16)|(uint32_t(p[2])<<8)|p[3];
}
pair<unsigned,unsigned> pngBounds(const unsigned char* p,size_t n){
    const unsigned char sig[]={137,80,78,71,13,10,26,10};
    need(n>=45&&n<=maxPng&&memcmp(p,sig,8)==0,"Gambar hanya mendukung PNG yang valid.");
    unsigned w=0,h=0,channels=0;
    vector<unsigned char> pixels;
    size_t off=8;
    bool data=false,ended=false,idatClosed=false;
    while(off<n){
        need(n-off>=12,"Chunk PNG terpotong.");
        const auto size=be32(p+off);
        need(size<=n-off-12,"Ukuran chunk PNG tidak valid.");
        const auto* type=p+off+4;const auto* contents=p+off+8;
        need(mz_crc32(0,type,4+size)==be32(contents+size),"CRC PNG tidak cocok.");
        const bool isData=memcmp(type,"IDAT",4)==0;
        if(data&&!isData)idatClosed=true;
        if(off==8){
            need(memcmp(type,"IHDR",4)==0&&size==13,"Header PNG tidak valid.");
            w=be32(contents);h=be32(contents+4);
            need(w&&h&&w<=8192&&h<=8192&&uint64_t(w)*h<=16000000,"Dimensi PNG melebihi batas.");
            const auto color=contents[9];
            channels=color==0?1u:color==2?3u:color==4?2u:color==6?4u:0u;
            need(contents[8]==8&&channels&&contents[10]==0&&contents[11]==0&&contents[12]==0&&
                 uint64_t(h)*(uint64_t(w)*channels+1)<=(32u<<20),
                 "Mode PNG terbatas pada gambar 8-bit non-interlaced dengan data terurai maksimal 32 MiB.");
        }else if(isData){
            need(!idatClosed,"Blok data PNG tidak berurutan.");
            data=data||size>0;
            pixels.insert(pixels.end(),contents,contents+size);
        }
        else if(memcmp(type,"IEND",4)==0){
            need(size==0&&off+12==n,"Penutup PNG tidak valid.");ended=true;
        }else{
            need(memcmp(type,"IHDR",4)!=0&&memcmp(type,"acTL",4)!=0&&
                memcmp(type,"fdAT",4)!=0&&memcmp(type,"fcTL",4)!=0,"PNG animasi atau struktur PNG tidak didukung.");
        }
        off+=size+12;
    }
    need(ended&&data,"PNG tidak memiliki data gambar lengkap.");
    const auto stride=static_cast<size_t>(w)*channels+1;
    vector<unsigned char> raw(stride*h);
    mz_ulong output=static_cast<mz_ulong>(raw.size()),consumed=static_cast<mz_ulong>(pixels.size());
    need(mz_uncompress2(raw.data(),&output,pixels.data(),&consumed)==MZ_OK&&output==raw.size()&&consumed==pixels.size(),
         "Isi PNG rusak atau dimensinya tidak sesuai dengan data.");
    for(size_t i=0;i<raw.size();i+=stride)need(raw[i]<=4,"Filter baris PNG tidak dikenal.");
    return {w,h};
}
bool pngPath(const string& s){
    if(s.size()<=11||s.size()>512||s.rfind("assets/",0)!=0||!pathSafe(s))return false;
    auto ext=s.substr(s.size()-4);
    for(char& c:ext)if(c>='A'&&c<='Z')c=static_cast<char>(c-'A'+'a');
    if(ext!=".png")return false;
    return s.find_first_not_of("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789._-/")==string::npos;
}
bool uuid(const wstring& id){
    if(id.size()!=36)return false;
    for(size_t i=0;i<36;++i){
        if(i==8||i==13||i==18||i==23){if(id[i]!=L'-')return false;continue;}
        if(!((id[i]>=L'0'&&id[i]<=L'9')||(id[i]>=L'a'&&id[i]<=L'f')||(id[i]>=L'A'&&id[i]<=L'F')))return false;
    }
    return true;
}
}

static ScheduleFile readImpl(const filesystem::path& path,vector<EmbeddedScheduleImage>* images){
    auto ext=path.extension().wstring();
    need(CompareStringOrdinal(ext.c_str(),-1,L".abw",-1,TRUE)==CSTR_EQUAL,"Pilih berkas jadwal berekstensi .abw.");
    Zip archive(path);
    const auto count=mz_zip_reader_get_num_files(&archive.zip);
    need(count>=2&&count<=20000,"Jumlah entri berkas jadwal tidak valid.");
    set<string> names;
    map<string,pair<unsigned,uint64_t>> entries;
    unsigned manifest=count,schedule=count;
    uint64_t total=0;
    for(unsigned i=0;i<count;++i){
        mz_zip_archive_file_stat s{};
        need(mz_zip_reader_file_stat(&archive.zip,i,&s),"Entri ZIP tidak dapat dibaca.");
        const unsigned n=mz_zip_reader_get_filename(&archive.zip,i,nullptr,0);
        need(n>1&&n<=65536,"Nama entri ZIP tidak valid.");
        string name(n,'\0');
        need(mz_zip_reader_get_filename(&archive.zip,i,name.data(),n)==n,"Nama entri ZIP tidak dapat dibaca.");
        name.pop_back();
        need(pathSafe(name)&&!s.m_is_directory&&!s.m_is_encrypted&&s.m_is_supported&&
            ((s.m_external_attr>>16)&0170000)!=0120000&&names.insert(name).second,
            "ZIP jadwal memuat entri tidak aman, tidak didukung, atau duplikat.");
        need(s.m_uncomp_size<=archiveCap-total,"Isi arsip jadwal terlalu besar.");
        total+=s.m_uncomp_size;
        if(name=="manifest.json")manifest=i;
        else if(name=="schedule.json")schedule=i;
        else {
            need(name.rfind("assets/",0)==0,"Arsip jadwal memuat entri yang tidak dikenal.");
            if(images)need(pngPath(name),"Berkas aset tidak didukung; hanya PNG terpaket.");
            entries.emplace(name,make_pair(i,s.m_uncomp_size));
        }
    }
    need(manifest<count&&schedule<count,"Manifest atau isi jadwal tidak ditemukan.");
    const auto m=archive.text(manifest,uint64_t{2}<<20), s=archive.text(schedule,uint64_t{50}<<20);
    Db db;
    Query mq(db,R"(SELECT ?1->>'format_version',?1->>'project_id',?1->>'title',?1->>'schedule_file',
       json_type(?1,'$.assets'),json_array_length(?1,'$.assets') WHERE json_valid(?1) AND json_type(?1)='object')");
    mq.bind(m);
    need(mq.row()&&mq.number(0)==1&&uuid(mq.text(1,36))&&mq.text(3,32)==L"schedule.json"&&
        mq.text(4,12)==L"array"&&mq.number(5)<=5000,"Manifest ABW tidak valid atau tidak didukung.");
    map<string,string> declarations;
    if(images){
        Query required(db,R"(SELECT json_type(?1,'$.missing_external_assets'),json_array_length(?1,'$.missing_external_assets'))");
        required.bind(m);
        need(required.row()&&required.text(0,12)==L"array"&&required.number(1)==0,
             "Jadwal merujuk aset luar atau daftar aset tidak sah.");
        need(entries.size()<=maxImages,"Jumlah gambar paket terlalu banyak.");
        Query declarationsQuery(db,R"(SELECT value->>'path',value->>'sha256',value->>'size_bytes',value->>'mime'
            FROM json_each(?1,'$.assets'))");
        declarationsQuery.bind(m);
        size_t zippedPng=0;
        while(declarationsQuery.row()){
            auto name=declarationsQuery.utf8(0),hex=declarationsQuery.utf8(1);
            auto found=entries.find(name);
            need(found!=entries.end()&&hex.size()==64&&hex.find_first_not_of("0123456789abcdef")==string::npos&&
                declarationsQuery.number(2)>0&&uint64_t(declarationsQuery.number(2))==found->second.second&&
                found->second.second<=maxPng&&found->second.second<=maxTotalPng-zippedPng&&
                declarationsQuery.text(3,16)==L"image/png"&&declarations.emplace(name,hex).second,
                "Manifest gambar tidak konsisten atau melampaui batas.");
            zippedPng+=static_cast<size_t>(found->second.second);
        }
        need(declarations.size()==entries.size(),"Paket berisi gambar yang tidak terdaftar.");
    }
    ScheduleFile out;
    out.title=mq.text(2,600);
    need(out.title.find_first_not_of(L" \t\r\n")!=wstring::npos,"Judul jadwal tidak valid.");
    Query sq(db,R"(SELECT ?1->>'formatVersion',?1->>'title',json_type(?1,'$.items'),json_array_length(?1,'$.items')
       WHERE json_valid(?1) AND json_type(?1)='object')");
    sq.bind(s);
    need(sq.row()&&sq.number(0)==1&&sq.text(1,600)==out.title&&sq.text(2,12)==L"array"&&sq.number(3)<=2000,
         "Isi ABW tidak cocok dengan manifest atau versi jadwal tidak didukung.");
    Query items(db,R"(SELECT value->>'itemType',value->>'$.snapshot.type',
       value->'$.snapshot.slides',json_type(value,'$.snapshot.slides'),
       coalesce(value->>'$.snapshot.title',value->>'$.snapshot.reference',value->>'$.snapshot.name',value->>'$.snapshot.label'),
       coalesce(value->>'notes',''),json_type(value,'$.backgroundSnapshot'),json_type(value,'$.audio'),value->>'$.snapshot.kind',value->>'$.snapshot.path',value->>'$.snapshot.sha256',json_type(value,'$.snapshot.managed'),coalesce(value->>'$.snapshot.versionCode',''),coalesce(value->>'$.snapshot.versionName','')
       FROM json_each(?1,'$.items') ORDER BY key)");
    items.bind(s);
    size_t idx=0,slideCount=0,ignored=0,background=0,audio=0;
    set<string> referenced;
    size_t loadedPng=0;
    while(items.row()){
        ++idx;
        const auto type=items.text(0,16);
        need(type==items.text(1,16),"Jenis item jadwal tidak cocok dengan isinya.");
        if(images){
            const auto anyAttachment=[&](int column){
                return sqlite3_column_type(items.ptr.get(),column)==SQLITE_TEXT&&items.text(column,8)!=L"null";
            };
            need(!anyAttachment(6)&&!anyAttachment(7),"Mode PNG tidak mendukung latar atau audio terlampir.");
            need(type!=L"logo","Mode PNG tidak mendukung item logo.");
            if(type==L"media"){
                auto name=items.utf8(9),hex=items.utf8(10);
                auto entry=entries.find(name);
                auto declaration=declarations.find(name);
                need(items.text(8,12)==L"image"&&items.text(11,8)==L"true"&&entry!=entries.end()&&
                     declaration!=declarations.end()&&hex==declaration->second&&images->size()<maxImages&&
                     entry->second.second<=maxTotalPng-loadedPng,"Item media bukan PNG terkelola dari paket.");
                auto blob=archive.raw(entry->second.first,maxPng);
                auto ptr=reinterpret_cast<const unsigned char*>(blob.data());
                need(sha256(ptr,blob.size())==hex,"Checksum gambar paket tidak cocok.");
                pngBounds(ptr,blob.size());
                images->push_back({out.items.size(),vector<unsigned char>(ptr,ptr+blob.size())});
                Item picture;
                picture.id=L"__abw_png_"+to_wstring(idx);
                picture.title=items.text(4,300);
                picture.notes=items.text(5,16384);
                picture.kind=ItemKind::Media;
                out.items.push_back(move(picture));
                loadedPng+=blob.size();referenced.insert(name);
                continue;
            }
            need(sqlite3_column_type(items.ptr.get(),9)==SQLITE_NULL&&
                 (sqlite3_column_type(items.ptr.get(),11)==SQLITE_NULL||items.text(11,8)==L"null"),
                 "Item teks mencantumkan aset yang tidak didukung.");
        }
        if(type==L"media"||type==L"logo"){++ignored;continue;}
        need(type==L"song"||type==L"scripture"||type==L"blank","Jenis item jadwal belum didukung.");
        Item item;
        // File-local IDs do not refer to any database record.
        item.id=L"__abw_file_"+to_wstring(idx);
        item.title=items.text(4,3000);
        item.notes=items.text(5,16384);
        item.kind=itemKind(type);
        if(item.kind==ItemKind::Scripture){
            item.editionCode=items.text(12,600);
            item.editionName=items.text(13,600);
        }
        if(type!=L"blank"){
            need(items.text(3,8)==L"array","Daftar slide jadwal tidak valid.");
            const auto blob=items.utf8(2);
            Query slide(db,R"(SELECT value->>'content',
                CASE WHEN json_type(value,'$.tagType')='text' THEN value->>'tagType' END,
                CASE WHEN json_type(value,'$.tagLabel')='text' THEN value->>'tagLabel' END
                FROM json_each(?1) ORDER BY key)");
            slide.bind(blob);
            while(slide.row()){
                need(++slideCount<=20000,"Jumlah slide di berkas jadwal terlalu banyak.");
                item.slides.push_back(slide.text(0,65536));
                const auto optional=[&](int col){return sqlite3_column_type(slide.ptr.get(),col)==SQLITE_TEXT?slide.text(col,65536):wstring{};};
                auto type=optional(1);
                if(type.empty())type=L"verse"; // Standard legacy default, never displayed as Bait by itself.
                item.slideSections.push_back({move(type),optional(2)});
            }
            need(!item.slides.empty(),"Item jadwal tidak punya slide.");
        }else item.slides.emplace_back();
        if(sqlite3_column_type(items.ptr.get(),6)==SQLITE_TEXT&&items.text(6,8)==L"object")++background;
        if(sqlite3_column_type(items.ptr.get(),7)==SQLITE_TEXT&&items.text(7,8)==L"object")++audio;
        out.items.push_back(move(item));
    }
    if(images)need(referenced.size()==declarations.size(),"Paket gambar memuat aset yang tidak dipakai.");
    need(!out.items.empty(),"Jadwal ini tidak berisi item teks atau slide kosong yang bisa dibuka.");
    if(ignored)out.warnings.push_back(to_wstring(ignored)+L" item media atau logo dilewati; belum didukung dari berkas ABW.");
    if(background||audio)out.warnings.push_back(L"Latar dan audio dari berkas ABW tidak dimuat.");
    return out;
}

namespace {
string utf8(const wstring& value){
    if(value.empty())return {};
    int n=WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,value.data(),static_cast<int>(value.size()),nullptr,0,nullptr,nullptr);
    need(n>0,"Teks jadwal tidak dapat disimpan sebagai UTF-8.");
    string out(static_cast<size_t>(n),'\0');
    need(WideCharToMultiByte(CP_UTF8,WC_ERR_INVALID_CHARS,value.data(),static_cast<int>(value.size()),out.data(),n,nullptr,nullptr)==n,
         "Teks jadwal tidak dapat disimpan sebagai UTF-8.");
    return out;
}
string escaped(const wstring& value,size_t limit){
    need(value.size()<=limit&&value.find(L'\0')==wstring::npos,"Teks jadwal melebihi batas atau rusak.");
    string result="\"";
    constexpr char digits[]="0123456789abcdef";
    for(unsigned char c:utf8(value)){
        if(c=='"'||c=='\\'){result+='\\';result+=static_cast<char>(c);}
        else if(c<32){result+="\\u00";result+=digits[c>>4];result+=digits[c&15];}
        else result+=static_cast<char>(c);
    }
    result+='"';
    return result;
}
wstring uid(){
    GUID g{};
    need(SUCCEEDED(CoCreateGuid(&g)),"ID baru jadwal tidak dapat dibuat.");
    wchar_t value[40]{};
    need(StringFromGUID2(g,value,40)==39,"ID baru jadwal tidak dapat ditulis.");
    return wstring(value+1,36); // Remove the enclosing braces.
}
string timestamp(){
    SYSTEMTIME now{};GetSystemTime(&now);
    char s[40]{};
    snprintf(s,sizeof(s),"%04u-%02u-%02uT%02u:%02u:%02uZ",
       unsigned(now.wYear),unsigned(now.wMonth),unsigned(now.wDay),
       unsigned(now.wHour),unsigned(now.wMinute),unsigned(now.wSecond));
    return s;
}
struct WriteZip{
    mz_zip_archive zip{};
    WriteZip(){need(mz_zip_writer_init_heap(&zip,0,0),"Paket jadwal tidak dapat dibuat.");}
    ~WriteZip(){mz_zip_writer_end(&zip);}
    void binary(const char* name,const vector<unsigned char>& content){
        need(mz_zip_writer_add_mem(&zip,name,content.data(),content.size(),MZ_NO_COMPRESSION),
             "Gambar PNG paket tidak dapat ditulis.");
    }
    void add(const char* name,const string& content){
        need(mz_zip_writer_add_mem(&zip,name,content.data(),content.size(),MZ_DEFAULT_LEVEL),
             "Paket jadwal tidak dapat ditulis.");
    }
};
// The generated staging path belongs exclusively to this call once CREATE_NEW succeeds.
struct NewSibling {
    filesystem::path path;
    HANDLE handle=INVALID_HANDLE_VALUE;
    bool cleanup=false;
    explicit NewSibling(filesystem::path p):path(move(p)){
        handle=CreateFileW(path.c_str(),GENERIC_WRITE,0,nullptr,CREATE_NEW,FILE_ATTRIBUTE_NORMAL,nullptr);
        need(handle!=INVALID_HANDLE_VALUE,"Berkas sementara jadwal tidak dapat dibuat.");
        cleanup=true;
    }
    ~NewSibling(){if(handle!=INVALID_HANDLE_VALUE)CloseHandle(handle);if(cleanup)DeleteFileW(path.c_str());}
    void publish(const filesystem::path& to,const void* data,size_t size){
        const auto* ptr=static_cast<const char*>(data);
        while(size){
            DWORD written=0,chunk=static_cast<DWORD>(size>(1u<<20)?(1u<<20):size);
            need(WriteFile(handle,ptr,chunk,&written,nullptr)&&written==chunk,"Gagal menulis paket jadwal.");
            ptr+=written;size-=written;
        }
        need(FlushFileBuffers(handle),"Gagal menyimpan paket jadwal ke disk.");
        const auto old=handle;
        handle=INVALID_HANDLE_VALUE;
        need(CloseHandle(old),"Gagal menutup paket jadwal.");
        need(MoveFileExW(path.c_str(),to.c_str(),MOVEFILE_WRITE_THROUGH),
             "Berkas jadwal sudah ada atau tidak dapat diterbitkan. Pilih nama baru.");
        cleanup=false;
    }
};
}
static void saveImpl(const filesystem::path& requested,const ScheduleFile& data,const vector<EmbeddedScheduleImage>* images){
    need(!requested.empty(),"Pilih lokasi berkas jadwal.");
    const auto dest=filesystem::absolute(requested);
    const auto ext=dest.extension().wstring();
    need(CompareStringOrdinal(ext.c_str(),-1,L".abw",-1,TRUE)==CSTR_EQUAL,"Gunakan ekstensi .abw untuk jadwal.");
    need(GetFileAttributesW(dest.c_str())==INVALID_FILE_ATTRIBUTES,"Nama berkas jadwal sudah dipakai.");
    need(!data.items.empty()&&data.items.size()<=2000,"Jumlah item jadwal tidak valid.");
    need(data.title.find_first_not_of(L" \t\r\n")!=wstring::npos,"Judul jadwal wajib diisi.");
    const auto title=escaped(data.title,300), time=timestamp(), id=utf8(uid());
    struct ImageWrite {const EmbeddedScheduleImage* image;string name,hash;unsigned w,h;};
    map<size_t,ImageWrite> pack;
    string assetJson;
    size_t totalPng=0;
    if(images){
        need(images->size()<=maxImages,"Jumlah gambar paket terlalu banyak.");
        for(const auto& row:*images){
            need(row.itemIndex<data.items.size()&&row.png.size()<=maxPng&&
                 row.png.size()<=maxTotalPng-totalPng,"Ukuran atau posisi gambar tidak sah.");
            const auto [w,h]=pngBounds(row.png.data(),row.png.size());
            const auto path="assets/image-"+to_string(row.itemIndex+1)+".png";
            const auto hex=sha256(row.png.data(),row.png.size());
            need(pack.emplace(row.itemIndex,ImageWrite{&row,path,hex,w,h}).second,"Dua gambar pada posisi jadwal yang sama.");
            if(!assetJson.empty())assetJson+=',';
            assetJson+="{\"path\":\""+path+"\",\"sha256\":\""+hex+"\",\"size_bytes\":"+to_string(row.png.size())+
                ",\"mime\":\"image/png\",\"original_name\":\"image-"+to_string(row.itemIndex+1)+".png\"}";
            totalPng+=row.png.size();
        }
    }
    const string manifest="{\"format_version\":1,\"app_version\":\"2.0.0\",\"project_id\":\""+id+
        "\",\"title\":"+title+",\"created_at\":\""+time+
        "\",\"schedule_file\":\"schedule.json\",\"assets\":["+assetJson+"],\"missing_external_assets\":[],\"licence_notices\":[]}";
    string schedule="{\"formatVersion\":1,\"appVersion\":\"2.0.0\",\"exportedAt\":\""+time+
        "\",\"title\":"+title+",\"serviceDate\":null,\"operator\":null,\"notes\":null,\"items\":[";
    size_t positions=0,slides=0;
    for(const auto& item:data.items){
        need(item.media.empty()&&item.background.empty(),"Jadwal yang memuat media atau latar belum dapat disimpan sebagai ABW.");
        const auto it=pack.find(positions);
        need(item.title.find_first_not_of(L" \t\r\n")!=wstring::npos&&(!item.slides.empty()||it!=pack.end()),
             "Item tanpa teks/slide belum dapat disimpan sebagai ABW.");
        if(positions++)schedule+=',';
        if(it!=pack.end()){
            need(item.kind==ItemKind::Media&&item.slides.empty(),"Gambar harus merupakan item media terpisah, bukan slide teks.");
            const auto& p=it->second;
            schedule+="{\"itemType\":\"media\",\"snapshot\":{\"type\":\"media\",\"assetId\":null,\"name\":"+escaped(item.title,300)+
                ",\"kind\":\"image\",\"path\":\""+p.name+"\",\"managed\":true,\"mime\":\"image/png\",\"durationMs\":null,\"width\":"+
                to_string(p.w)+",\"height\":"+to_string(p.h)+",\"sha256\":\""+p.hash+
                "\",\"fit\":\"contain\",\"loopPlayback\":false,\"volume\":1}";
        }else if(item.kind==ItemKind::Blank||(item.kind==ItemKind::Unknown&&item.slides.size()==1&&item.slides[0].empty()))
            schedule+="{\"itemType\":\"blank\",\"snapshot\":{\"type\":\"blank\",\"label\":"+escaped(item.title,3000)+"}";
        else{
            if(images)need(item.kind==ItemKind::Unknown||item.kind==ItemKind::Song||item.kind==ItemKind::Scripture,
                          "Jenis item ini belum dapat disimpan sebagai jadwal PNG.");
            if(item.kind==ItemKind::Scripture)
                schedule+="{\"itemType\":\"scripture\",\"snapshot\":{\"type\":\"scripture\",\"versionCode\":"+
                    escaped(item.editionCode,600)+",\"versionName\":"+escaped(item.editionName,600)+
                    ",\"showReference\":true,\"splitMode\":\"combined\",\"verses\":[],\"reference\":"+
                    escaped(item.title,3000)+",\"slides\":[";
            else schedule+="{\"itemType\":\"song\",\"snapshot\":{\"type\":\"song\",\"songId\":null,\"title\":"+
                escaped(item.title,3000)+",\"slides\":[";
            for(size_t i=0;i<item.slides.size();++i){
                need(++slides<=20000,"Jumlah slide jadwal melebihi batas.");
                if(i)schedule+=',';
                const auto& section=item.slideSection(i);
                schedule+="{\"content\":"+escaped(item.slides[i],65536)+",\"tagType\":"+escaped(wstring(sectionTypeForWire(section)),65536)+
                    ",\"tagLabel\":"+escaped(section.label,65536)+"}";
                need(schedule.size()<=(size_t{50}<<20)-128,"Data jadwal terlalu besar.");
            }
            schedule+="],\"showLabels\":false}";
        }
        schedule+=",\"backgroundSnapshot\":null,\"notes\":"+escaped(item.notes,16384)+
              ",\"audio\":null,\"audioVolume\":1,\"audioMuted\":false,\"audioLoop\":true}";
        need(schedule.size()<=(size_t{50}<<20)-2,"Data jadwal terlalu besar.");
    }
    schedule+="]}";
    WriteZip archive;
    for(const auto& record:pack)archive.binary(record.second.name.c_str(),record.second.image->png);
    archive.add("schedule.json",schedule);
    archive.add("manifest.json",manifest);
    void* raw=nullptr;
    size_t bytes=0;
    need(mz_zip_writer_finalize_heap_archive(&archive.zip,&raw,&bytes),"Paket jadwal tidak dapat diselesaikan.");
    unique_ptr<void,decltype(&mz_free)> packet(raw,&mz_free);
    const auto parent=dest.parent_path();
    NewSibling stage(parent/(L".abw-save-"+uid()+L".tmp"));
    stage.publish(dest,packet.get(),bytes);
}
ScheduleFile readScheduleFile(const filesystem::path& path){return readImpl(path,nullptr);}
void saveScheduleFile(const filesystem::path& path,const ScheduleFile& data){saveImpl(path,data,nullptr);}
void verifyScheduleImagePng(const vector<unsigned char>& bytes){pngBounds(bytes.data(),bytes.size());}
ImageScheduleFile readImageScheduleFile(const filesystem::path& path){
    ImageScheduleFile out;
    out.schedule=readImpl(path,&out.images);
    return out;
}
void saveImageScheduleFile(const filesystem::path& path,const ImageScheduleFile& data){saveImpl(path,data.schedule,&data.images);}
}