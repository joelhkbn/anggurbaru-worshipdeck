
#include "ews_import.hpp"
#include <algorithm>
#include <array>
#include <miniz.h>
#include <cmath>
#include <cstring>
#include <cwctype>
#include <fstream>
#include <windows.h>

namespace abw::ews {
namespace {
constexpr std::size_t Header=0x3e, Record=0x718, FileLimit=128u*1024*1024,
    ItemLimit=20000, BlobLimit=32u*1024*1024, PreviewLimit=32u*1024*1024;
unsigned byte(std::string_view s, std::size_t i) { return static_cast<unsigned char>(s[i]); }
unsigned little(std::string_view s, std::size_t p, unsigned n) {
    unsigned value=0;
    for(unsigned i=0;i<n;++i) value |= byte(s,p+i)<<(8*i);
    return value;
}
std::wstring trim(std::wstring s) {
    const auto first=s.find_first_not_of(L" \t\r\n\u00a0");
    return first==s.npos ? L"" : s.substr(first,s.find_last_not_of(L" \t\r\n\u00a0")-first+1);
}
std::wstring cp1252(std::string_view s) {
    if(s.empty()) return {};
    const int size=static_cast<int>(s.size());
    std::wstring out(s.size(),0);
    if(!MultiByteToWideChar(1252,0,s.data(),size,out.data(),size)) return {};
    return out;
}
std::wstring field(std::string_view s, std::size_t offset, std::size_t n) {
    auto part=s.substr(offset,n);
    return trim(cp1252(part.substr(0,part.find('\0'))));
}
bool alpha(char c) {return (c>='a' && c<='z') || (c>='A' && c<='Z');}
int hex(char c) {
    if(c>='0' && c<='9') return c-'0';
    if(c>='a' && c<='f') return c-'a'+10;
    if(c>='A' && c<='F') return c-'A'+10;
    return -1;
}
bool destination(std::string_view w) {
    constexpr std::string_view ignored[]={"fonttbl","colortbl","stylesheet","info","pict",
        "header","footer","footnote","annotation","object","pnseclvl","pntext","listtable",
        "listoverridetable","generator","themedata","colorschememapping","latentstyles",
        "datastore","xmlnstbl","fldinst"};
    return std::find(std::begin(ignored),std::end(ignored),w)!=std::end(ignored);
}
// Plain text only. No RTF object loading, media activation, formatting, or file access.
bool decode(std::string_view raw,std::wstring& text) {
    if(raw.substr(0,5)!="{\\rtf") {
        text=cp1252(raw);
        return text.find(L'\0')==text.npos;
    }
    struct Group { bool skip=false; int uc=1; };
    std::vector<Group> groups;
    int fallback=0;
    const auto emit=[&](wchar_t c) {
        if(fallback>0) --fallback;
        else if(!groups.empty() && !groups.back().skip && c!=0) text+=c;
    };
    const auto emitByte=[&](char c) {
        if(static_cast<unsigned char>(c)<128) emit(static_cast<wchar_t>(c));
        else {
            wchar_t w=0;
            if(MultiByteToWideChar(1252,0,&c,1,&w,1)) emit(w);
        }
    };
    for(std::size_t i=0;i<raw.size();) {
        const char c=raw[i++];
        if(c=='{') {
            if(groups.size()>=256) return false;
            const Group current=groups.empty()?Group{}:groups.back();
            groups.push_back(current);
        } else if(c=='}') {
            if(groups.empty()) return false;
            groups.pop_back();
            fallback=0;
        } else if(c=='\\') {
            if(i>=raw.size() || groups.empty()) return false;
            const char next=raw[i];
            if(next=='*') { groups.back().skip=true; ++i; }
            else if(next=='\'' && i+2<raw.size() && hex(raw[i+1])>=0 && hex(raw[i+2])>=0) {
                emitByte(static_cast<char>(16*hex(raw[i+1])+hex(raw[i+2])));
                i+=3;
            } else if(alpha(next)) {
                auto start=i++;
                while(i<raw.size() && alpha(raw[i])) ++i;
                auto word=raw.substr(start,i-start);
                const bool negative=i<raw.size() && raw[i]=='-';
                if(negative) ++i;
                int value=0;
                while(i<raw.size() && raw[i]>='0' && raw[i]<='9') {
                    value=std::min(100000000,10*value+raw[i++]-'0');
                }
                if(i<raw.size() && raw[i]==' ') ++i;
                if(word=="bin") {
                    if(negative || static_cast<std::size_t>(value)>raw.size()-i) return false;
                    i+=value;
                    continue;
                }
                if(destination(word)) groups.back().skip=true;
                if(groups.back().skip) continue;
                if(word=="par" || word=="line" || word=="row" || word=="cell") emit(L'\n');
                else if(word=="tab") emit(L'\t');
                else if(word=="uc") groups.back().uc=negative?1:std::min(value,16);
                else if(word=="u") {
                    if((negative && value>32768) || (!negative && value>65535)) return false;
                    fallback=0;
                    emit(static_cast<wchar_t>(negative ? 65536-value : value));
                    fallback=groups.back().uc;
                }
            } else {
                ++i;
                if(next=='\\' || next=='{' || next=='}') emitByte(next);
                else if(next=='~') emit(L' ');
                else if(next=='_') emit(L'-');
            }
        } else if(c!='\r' && c!='\n') emitByte(c);
    }
    return groups.empty();
}
SlideSection sectionLabel(std::wstring s) {
    if(!s.empty() && s.back()==L':') s=trim(s.substr(0,s.size()-1));
    if(s.size()>40) return {};
    const auto original=s;
    for(auto& c:s) c=static_cast<wchar_t>(std::towlower(c));
    constexpr std::pair<std::wstring_view,const wchar_t*> tags[]={
        {L"verse",L"verse"},{L"ayat",L"verse"},{L"chorus",L"chorus"},{L"reff",L"chorus"},{L"refrain",L"chorus"},
        {L"bridge",L"bridge"},{L"pre-chorus",L"pre_chorus"},{L"pre chorus",L"pre_chorus"},{L"prechorus",L"pre_chorus"},
        {L"tag",L"tag"},{L"intro",L"intro"},{L"ending",L"ending"},{L"outro",L"ending"},{L"custom",L"custom"},{L"slide",L"slide"}};
    for(const auto& entry:tags) {
        const auto key=entry.first;
        if(s==key) return {entry.second,original};
        if(s.size()<=key.size() || s.compare(0,key.size(),key)!=0) continue;
        auto tail=trim(s.substr(key.size()));
        if(!tail.empty() && tail.find_first_not_of(L"0123456789")==tail.npos) return {entry.second,original};
    }
    return {};
}
std::vector<std::wstring> split(const std::wstring& text,std::vector<SlideSection>& sections) {
    std::vector<std::wstring> result, section;
    std::size_t lines=0;
    auto finish=[&] {
        const auto tag=section.empty()?SlideSection{}:sectionLabel(section.front());
        const auto begin=tag.type.empty()?0u:1u;
        const auto step=(section.size()-begin>8)?4u:8u;
        for(std::size_t i=begin;i<section.size();) {
            std::wstring slide;
            const auto end=std::min(i+step,section.size());
            for(;i<end;++i) {
                if(!slide.empty()) slide+=L'\n';
                slide+=section[i];
            }
            result.push_back(std::move(slide));
            sections.push_back(tag);
        }
        section.clear();
    };
    for(std::size_t begin=0;begin<text.size();) {
        const auto end=text.find_first_of(L"\r\n",begin);
        auto line=trim(text.substr(begin,end-begin));
        if(line.empty()) finish();
        else {
            if(++lines>16384){sections.clear();return {};}
            section.push_back(std::move(line));
        }
        if(end==text.npos) break;
        begin=end+1;
        if(text[end]==L'\r' && begin<text.size() && text[begin]==L'\n') ++begin;
    }
    finish();
    return result;
}
const wchar_t* kind(unsigned type) {
    switch(type) {
    case 2: return L"Alkitab";
    case 3: return L"PowerPoint";
    case 4: case 5: case 7: case 9: return L"Media";
    case 6: return L"DVD";
    case 8: return L"Audio";
    default: return L"Tidak dikenal";
    }
}
bool inflateZlib(std::string_view data,std::size_t limit,std::string& out) {
    mz_stream stream{};
    if(mz_inflateInit(&stream)!=MZ_OK) return false;
    struct Cleanup { mz_stream* stream; ~Cleanup() { mz_inflateEnd(stream); } } cleanup{&stream};
    stream.next_in=reinterpret_cast<const unsigned char*>(data.data());
    stream.avail_in=static_cast<unsigned>(data.size());
    std::array<unsigned char,16384> buffer{};
    for(;;) {
        const auto capacity=std::min(buffer.size(),limit-out.size()+1);
        stream.next_out=buffer.data();
        stream.avail_out=static_cast<unsigned>(capacity);
        const int result=mz_inflate(&stream,MZ_NO_FLUSH);
        const auto amount=capacity-stream.avail_out;
        const auto available=limit-out.size();
        out.append(reinterpret_cast<const char*>(buffer.data()),std::min(amount,available));
        if(amount>available) return false;
        if(result==MZ_STREAM_END) return stream.avail_in==0;
        if(result!=MZ_OK || (!amount && !stream.avail_in)) return false;
    }
}
Preview error(const wchar_t* message) { return {{},message}; }
}
Preview parse(std::string_view s, const Inflate& inflate) {
    if(s.size()>FileLimit) return error(L"Berkas jadwal lebih dari 128 MiB.");
    if(s.size()<Header || s.substr(0,0x22)!="EasyWorship Schedule File Version ")
        return error(L"Header jadwal EasyWorship tidak dikenali.");
    double version=0;
    static_assert(sizeof(version)==8);
    std::memcpy(&version,s.data()+0x28,8); // Windows x86/x64, IEEE-754 little-endian.
    if(s.substr(0x22,4)!="   5" || !std::isfinite(version) || version<2.2 || version>6)
        return error(L"Versi jadwal tidak didukung (v5 saja).");
    const std::size_t count=little(s,0x38,4), stride=little(s,0x3c,2);
    if(count>ItemLimit || stride<Record || count>(s.size()-Header)/stride)
        return error(L"Tabel item jadwal terpotong atau tidak valid.");
    const auto table=Header+count*stride;
    Preview preview;
    preview.rows.reserve(count);
    std::size_t remaining=PreviewLimit;
    for(std::size_t i=0;i<count;++i) {
        const auto record=s.substr(Header+i*stride,stride);
        Row row;
        row.title=field(record,0,51);
        if(row.title.empty()) row.title=L"Item "+std::to_wstring(i+1);
        auto type=byte(record,0x334);
        if(type==0) type=field(record,0x33,51).empty()?1:3;
        if(type!=1) {
            row.kind=kind(type);
            row.status=Status::Unsupported;
        } else {
            row.kind=L"Lagu";
            const std::size_t offset=little(record,0x320,4);
            if(offset<table || offset>s.size()-4) row.reason=L"Offset lirik tidak valid.";
            else {
                const std::size_t length=little(s,offset,4);
                if(!length || length>BlobLimit || length>s.size()-offset-4)
                    row.reason=L"Ukuran lirik tidak valid.";
                else if(!inflate) row.reason=L"Dekoder lirik belum tersedia.";
                else if(!remaining) row.reason=L"Batas data pratinjau tercapai.";
                else {
                    std::string uncompressed;
                    const auto limit=std::min(remaining,BlobLimit);
                    std::wstring text;
                    const bool ok=inflate(s.substr(offset+4,length),limit,uncompressed);
                    remaining-=std::min(limit,uncompressed.size());
                    if(!ok || uncompressed.size()>limit || !decode(uncompressed,text))
                        row.reason=L"Lirik tidak dapat dibaca.";
                    else {
                        row.slides=split(text,row.slideSections);
                        if(row.slides.empty()) row.reason=L"Lirik kosong.";
                        else {
                            row.author=field(record,0x133,51);
                            row.copyright=field(record,0x166,51);
                            row.songNumber=field(record,0x582,12);
                            row.notes=field(record,0x483,255);
                            row.status=Status::Song;
                        }
                    }
                }
            }
        }
        preview.rows.push_back(std::move(row));
    }
    return preview;
}
Preview parse(std::string_view bytes) { return parse(bytes,inflateZlib); }
Preview read(const std::filesystem::path& path) { return read(path,inflateZlib); }
Preview read(const std::filesystem::path& path, const Inflate& inflate) {
    auto extension=path.extension().wstring();
    for(auto& c:extension) c=static_cast<wchar_t>(std::towlower(c));
    if(extension!=L".ews") return error(L"Pilih berkas jadwal .ews.");
    std::ifstream file(path,std::ios::binary | std::ios::ate);
    if(!file) return error(L"Berkas jadwal tidak dapat dibuka.");
    const auto size=file.tellg();
    if(size<0 || size>static_cast<std::streamoff>(FileLimit))
        return error(L"Ukuran berkas jadwal tidak didukung.");
    std::string bytes(static_cast<std::size_t>(size),0);
    file.seekg(0);
    if(!file.read(bytes.data(),static_cast<std::streamsize>(bytes.size())) ||
        file.peek()!=std::char_traits<char>::eof())
        return error(L"Berkas jadwal berubah saat dibaca atau tidak dapat dibaca.");
    return parse(bytes,inflate);
}
}

