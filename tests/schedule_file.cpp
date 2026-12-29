#include "schedule_file.hpp"
#include <windows.h>
#include <iostream>
#include <stdexcept>
int wmain(int argc,wchar_t** argv){
    if(argc!=3)return 2;
    const std::filesystem::path fixtures(argv[1]);
    try{
        auto parsed=abw::readScheduleFile(argv[2]);
        if(parsed.items.size()!=4||parsed.warnings.empty()||
           parsed.items.front().title!=L"Fajar Baru (Contoh)"||parsed.items[1].slides.empty())
            throw std::runtime_error("Legacy sample mismatch");
        auto synthetic=abw::readScheduleFile(fixtures/L"good.abw");
        if(synthetic.title!=L"Ibadah Uji É"||synthetic.items.size()!=2||
           synthetic.items[0].slides!=std::vector<std::wstring>{L"Dua\nbaris",L"Reff",L"Chorus"}||
           synthetic.items[0].kind!=abw::ItemKind::Song||synthetic.items[1].kind!=abw::ItemKind::Scripture||synthetic.items[0].notes!=L"operator"||!synthetic.items[0].media.empty()||synthetic.warnings.empty())
            throw std::runtime_error("Synthetic ABW mismatch");
        if(synthetic.items[0].slideSections!=std::vector<abw::SlideSection>{{L"verse",L"Verse 2"},{L"chorus",L"Chorus"},{L"verse",L""}}||
           abw::operatorSection(synthetic.items[0].slideSection(0))!=L"Bait 2"||
           abw::operatorSection(synthetic.items[0].slideSection(1))!=L"Reff"||
           !abw::operatorSection(synthetic.items[0].slideSection(2)).empty()||
           !abw::operatorSection(synthetic.items[1].slideSection(0)).empty())
            throw std::runtime_error("Unchanged lyrics or source-only section metadata failed");
        if(abw::operatorSection({L"verse",L"Ayat 3"})!=L"Ayat 3"||
           abw::operatorSection({L"verse",L"3"},false)!=L"3")
            throw std::runtime_error("A scripture Ayat label must not become a song Bait");
        abw::Engine engine;
        engine.prepare(synthetic.items[0]);
        if(!engine.goLive())throw std::runtime_error("Tagged song did not go Live");
        for(const auto& text:synthetic.items[0].slides){
            if(engine.text()!=text)throw std::runtime_error("Operator-only label entered the projected lyric");
            engine.next();
        }
        for(const auto& label:{L"traversal",L"external",L"duplicate",L"symlink",L"manifest",L"title",L"malformed",L"empty"}){
            bool rejected=false;
            try{abw::readScheduleFile(fixtures/(std::wstring(label)+L".abw"));}catch(const std::exception&){rejected=true;}
            if(!rejected)throw std::runtime_error("Unsafe ABW accepted");
        }
        const auto newFile=fixtures/(L"saved-"+std::to_wstring(GetCurrentProcessId())+L"-"+std::to_wstring(GetTickCount64())+L".abw");
        if(std::filesystem::exists(newFile))throw std::runtime_error("Output path must be new");
        abw::saveScheduleFile(newFile,synthetic);
        struct ScratchCleanup {
            const std::filesystem::path& path;
            ~ScratchCleanup(){std::error_code error;std::filesystem::remove(path,error);}
        } cleanup{newFile};
        const auto roundtrip=abw::readScheduleFile(newFile);
        if(roundtrip.title!=synthetic.title||roundtrip.items.size()!=synthetic.items.size()||
           roundtrip.items[0].slides!=synthetic.items[0].slides||
           roundtrip.items[0].slideSections!=synthetic.items[0].slideSections||
           !abw::operatorSection(roundtrip.items[1].slideSection(0)).empty()||
           roundtrip.items[0].notes!=synthetic.items[0].notes||roundtrip.items[1].kind!=abw::ItemKind::Scripture)
            throw std::runtime_error("ABW Save As round-trip mismatch");
        bool refused=false;
        try{abw::saveScheduleFile(newFile,synthetic);}catch(const std::exception&){refused=true;}
        if(!refused)throw std::runtime_error("Save As overwrote an existing file");
        synthetic.items[0].media=L"not-permitted.mp4";
        const auto notWritten=fixtures/L"must-not-exist.abw";
        refused=false;
        try{abw::saveScheduleFile(notWritten,synthetic);}catch(const std::exception&){refused=true;}
        if(!refused||std::filesystem::exists(notWritten))throw std::runtime_error("Save As silently lost media");
        std::cout<<"ABW validated: one repository sample and nine independently constructed fixtures.\n";
    }catch(const std::exception& e){std::cerr<<e.what()<<'\n';return 1;}
}
