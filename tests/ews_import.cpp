
#include "ews_import.hpp"
#include "miniz.h"
#include <cstring>
#include <iostream>
#include <stdexcept>
#define CHECK(expr) do {if(!(expr)){std::cerr<<__LINE__<<" "<<#expr<<"\n";return 1;}}while(false)
namespace {
void put(std::string& data,std::size_t p,unsigned number,unsigned n) {
    for(unsigned i=0;i<n;++i) data[p+i]=static_cast<char>(number>>(8*i));
}
std::string packed(std::string_view text) {
    mz_ulong length=mz_compressBound(static_cast<mz_ulong>(text.size()));
    std::string out(length,0);
    if(mz_compress2(reinterpret_cast<unsigned char*>(out.data()),&length,
        reinterpret_cast<const unsigned char*>(text.data()),static_cast<mz_ulong>(text.size()),
        MZ_DEFAULT_COMPRESSION)!=MZ_OK) throw std::runtime_error("fixture compression failed");
    out.resize(length);
    return out;
}
}
int main() {
    constexpr std::size_t H=0x3e,R=0x718;
    std::string data(H+5*R,0);
    data.replace(0,0x26,"EasyWorship Schedule File Version    5");
    const double v=5.0;
    std::memcpy(data.data()+0x28,&v,8);
    put(data,0x38,5,4);
    put(data,0x3c,R,2);
    auto row=[&](unsigned i,std::string_view title,unsigned type,std::string_view rtf) {
        const auto start=H+i*R;
        data.replace(start,title.size(),title);
        put(data,start+0x334,type,1);
        if(rtf.empty()) return;
        const auto blob=packed(rtf);
        const auto offset=data.size();
        put(data,start+0x320,static_cast<unsigned>(offset),4);
        data.resize(offset+4);
        put(data,offset,static_cast<unsigned>(blob.size()),4);
        data+=blob;
    };
    row(0,"Fixture Song",1,R"({\rtf1{\fonttbl{\f0 Arial;}}Verse 1\par Line one\par\par Chorus\par It\'92s test \u233?})");
    row(1,"Slides",3,"");
    row(2,"Broken",1,"");
    row(3,"Other song",0,"Verse 2\r\nZ\r\n\r\nY");
    row(4,"Legacy presentation",0,"");
    data.replace(H+4*R+0x33,9,"deck.pptx");
    data.replace(H+0x133,8,"Test Guy");
    using namespace abw::ews;
    const auto report=parse(data);
    CHECK(report.error.empty() && report.rows.size()==5);
    CHECK(report.rows[0].status==Status::Song && report.rows[0].author==L"Test Guy");
    CHECK(report.rows[0].slides.size()==2 && report.rows[0].slides[0]==L"Line one");
    CHECK(report.rows[0].slides[1]==L"It\u2019s test \u00e9");
    CHECK((report.rows[0].slideSections==std::vector<abw::SlideSection>{{L"verse",L"Verse 1"},{L"chorus",L"Chorus"}}));
    CHECK(abw::operatorSection(report.rows[0].slideSections[0])==L"Bait 1");
    CHECK(abw::operatorSection(report.rows[0].slideSections[1])==L"Reff");
    CHECK(report.rows[1].status==Status::Unsupported && report.rows[1].kind==L"PowerPoint");
    CHECK(report.rows[2].status==Status::Unreadable && !report.rows[2].reason.empty());
    CHECK(report.rows[3].status==Status::Song && report.rows[3].slides.size()==2);
    CHECK(report.rows[3].slideSections.size()==2 && report.rows[3].slideSections[1].type.empty());
    CHECK(abw::operatorSection(report.rows[3].slideSections[1]).empty());
    CHECK(report.rows[4].status==Status::Unsupported);
    CHECK(!parse(data.substr(0,H+R)).error.empty());
    CHECK(!parse("not a schedule").error.empty());
    auto mistagged=data;
    mistagged[0x25]='7';
    CHECK(!parse(mistagged).error.empty());
    CHECK(parse(data,{}).rows[0].status==Status::Unreadable);
    const auto uncompressed=parse(data,[&](std::string_view,std::size_t bound,std::string& out) {
        if(!bound) return false;
        out=R"({\rtf1{\*\generator HIDDEN;}{\pict\bin3 {x}}\uc2 Verse 3\par \u1046??\~OK})";
        return true;
    });
    CHECK(uncompressed.rows[0].slides.size()==1);
    CHECK(uncompressed.rows[0].slides[0]==L"\u0416 OK");

    const auto deep=parse(data,[](std::string_view,std::size_t,std::string& out) {
        out="{\\rtf1" + std::string(260,'{') + "too deep" + std::string(261,'}');
        return true;
    });
    CHECK(deep.rows[0].status==Status::Unreadable);

    auto changed=data;
    put(changed,0x38,20001,4);
    CHECK(!parse(changed).error.empty());
    changed=data;
    put(changed,0x3c,R-1,2);
    CHECK(!parse(changed).error.empty());
    changed=data;
    const double invalidVersion=7.0;
    std::memcpy(changed.data()+0x28,&invalidVersion,8);
    CHECK(!parse(changed).error.empty());

    changed=data;
    const auto firstBlob=H+5*R;
    changed[firstBlob+5]^=0x3f; // Invalid zlib header in first song; later song remains usable.
    auto partial=parse(changed);
    CHECK(partial.error.empty() && partial.rows[0].status==Status::Unreadable);
    CHECK(partial.rows[3].status==Status::Song && partial.rows[3].slides[1]==L"Y");
    changed=data;
    const auto originalLength=static_cast<unsigned char>(changed[firstBlob]) |
        (static_cast<unsigned>(static_cast<unsigned char>(changed[firstBlob+1]))<<8);
    put(changed,firstBlob,originalLength+1,4); // Trailing non-stream byte.
    partial=parse(changed);
    CHECK(partial.rows[0].status==Status::Unreadable && partial.rows[3].status==Status::Song);
    changed=data;
    put(changed,H+0x320,H,4);
    CHECK(parse(changed).rows[0].status==Status::Unreadable);
    changed=data;
    put(changed,firstBlob,32u*1024*1024+1,4);
    CHECK(parse(changed).rows[0].status==Status::Unreadable);
    std::cout<<"ews preview OK\n";
}

