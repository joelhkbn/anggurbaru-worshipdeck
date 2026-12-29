#include "transition_setting.hpp"
#include <iostream>
using namespace abw::transition;
#define CHECK(x) do{if(!(x)){std::cerr<<__LINE__<<": " #x "\n";return 1;}}while(0)
int main(){
    wchar_t folder[MAX_PATH+1]{},name[39]{};
    const auto n=GetTempPathW(MAX_PATH,folder);
    GUID id{};
    CHECK(n&&n<MAX_PATH&&SUCCEEDED(CoCreateGuid(&id))&&StringFromGUID2(id,name,39));
    const auto profile=std::filesystem::path(folder)/name;
    CHECK(std::filesystem::create_directory(profile));
    struct Cleanup { std::filesystem::path path; ~Cleanup(){std::error_code ec;std::filesystem::remove(settingPath(path),ec);std::filesystem::remove(path,ec);} } cleanup{profile};
    CHECK(loadSetting(profile).kind==Kind::Cut&&std::filesystem::is_empty(profile));
    CHECK(saveSetting(profile,Kind::Fade)&&loadSetting(profile).kind==Kind::Fade);
    CHECK(saveSetting(profile,Kind::Cut)&&loadSetting(profile).kind==Kind::Cut);
    {std::ofstream f(settingPath(profile),std::ios::binary);f<<"fade-extra";}
    CHECK(loadSetting(profile).kind==Kind::Cut);
    CHECK(!saveSetting(profile/L"missing",Kind::Fade)&&!std::filesystem::exists(profile/L"missing"));
    CHECK(std::filesystem::remove(settingPath(profile))&&std::filesystem::create_directory(settingPath(profile)));
    CHECK(!saveSetting(profile,Kind::Fade));
    CHECK(std::distance(std::filesystem::directory_iterator(profile),std::filesystem::directory_iterator{})==1);
    std::cout<<"Transition preference persists, defaults safely, and cleans failed writes\n";
}