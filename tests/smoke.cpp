#include <windows.h>
#include <string>
#include <cassert>
int wmain(int argc,wchar_t**argv){
assert(argc==2);
std::wstring command=L"\""+std::wstring(argv[1])+L"\" --self-test";
STARTUPINFOW si{sizeof(si)}; PROCESS_INFORMATION pi{};
assert(CreateProcessW(nullptr,command.data(),nullptr,nullptr,FALSE,0,nullptr,nullptr,&si,&pi));
assert(WaitForSingleObject(pi.hProcess,20000)==WAIT_OBJECT_0);
DWORD result=1;
assert(GetExitCodeProcess(pi.hProcess,&result)&&result==0);
CloseHandle(pi.hThread);CloseHandle(pi.hProcess);
}
