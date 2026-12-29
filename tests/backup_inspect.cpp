#include "backup_inspect.hpp"
#include <iostream>
#include <stdexcept>
int wmain(int argc,wchar_t** argv){
    if(argc!=2)return 2;
    std::filesystem::path directory(argv[1]);
    unsigned failures=0;
    for(const auto* name:{"good","empty"}){
        try{
            auto r=abw::inspectLegacyBackup(directory/(std::string(name)+".abbackup"));
            if(r.filesVerified!=1||r.appSchemaVersion!=2||!r.databaseIntegrityChecked||
               r.appVersion!="1.3.5"||r.bytesVerified<4096)throw std::runtime_error("Unexpected result");
            std::cout<<name<<": verified\n";
        }catch(const std::exception& e){std::cerr<<name<<": "<<e.what()<<"\n";++failures;}
    }
    for(const auto* name:{"traversal","unc","symlink","extra","duplicates","checksum","size","schema",
                           "schema-mismatch","format","bad-db","reserved","outside","db-path","corrupt"}){
        try{
            abw::inspectLegacyBackup(directory/(std::string(name)+".abbackup"));
            std::cerr<<name<<": must reject\n";++failures;
        }catch(const std::exception& e){std::cout<<name<<": rejected ("<<e.what()<<")\n";}
    }
    return failures?1:0;
}
