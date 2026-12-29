#ifndef NOMINMAX
#define NOMINMAX
#endif
#include "player.hpp"
#include <mfapi.h>
#include <mfidl.h>
#include <mfreadwrite.h>
#include <wincodec.h>
#include <wrl/client.h>
#include <mmsystem.h>
#include <array>
#include <algorithm>
#include <cstring>
#include <cwchar>
#include <cstddef>
#include <cstdint>
#include <chrono>
#include <condition_variable>
#include <mutex>
#include <thread>
#include <vector>

#pragma comment(lib, "mfuuid.lib")
#pragma comment(lib, "winmm.lib")
#pragma comment(lib, "windowscodecs.lib")
#pragma comment(lib, "ole32.lib")
#pragma comment(lib, "gdi32.lib")

namespace abw {
namespace {
using Microsoft::WRL::ComPtr;
using Clock=std::chrono::steady_clock;
void check(HRESULT hr) { if(FAILED(hr)) throw hr; }

class MfRuntime {
    HMODULE platform_{}, reader_{};
    bool tried_{}, started_{};
    HRESULT status_{HRESULT_FROM_WIN32(ERROR_MOD_NOT_FOUND)};
    static HMODULE loadSystem(const wchar_t* dll) {
#if defined(ABW_TEST_NO_MF)
        (void)dll;
        return nullptr;
#else
        wchar_t path[MAX_PATH]{};
        const auto len=GetSystemDirectoryW(path,ARRAYSIZE(path));
        const auto dllLen=std::wcslen(dll);
        if(!len || len>=ARRAYSIZE(path) || len+1+dllLen>=ARRAYSIZE(path))return nullptr;
        path[len]=L'\\';
        std::wmemcpy(path+len+1,dll,dllLen+1);
        // A missing safe loader on an unpatched SP1 disables playback, not startup.
        return LoadLibraryExW(path,nullptr,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);
#endif
    }
    template<class T> static bool bind(HMODULE module,const char* name,T& dest) {
#if defined(ABW_TEST_MISSING_MF_EXPORT)
        if(std::strcmp(name,"MFCreateSourceReaderFromURL")==0)return false;
#endif
        dest=reinterpret_cast<T>(GetProcAddress(module,name));
        return dest!=nullptr;
    }
public:
    decltype(&::MFStartup) startup{};
    decltype(&::MFShutdown) shutdown{};
    decltype(&::MFCreateAttributes) createAttributes{};
    decltype(&::MFCreateMediaType) createMediaType{};
    decltype(&::MFCreateWaveFormatExFromMFMediaType) createWaveFormat{};
    decltype(&::MFGetStrideForBitmapInfoHeader) getStride{};
    decltype(&::MFCreateSourceReaderFromURL) createSourceReader{};

    MfRuntime()=default;
    MfRuntime(const MfRuntime&)=delete;
    MfRuntime& operator=(const MfRuntime&)=delete;
    ~MfRuntime() {
        if(started_)shutdown();
        if(reader_)FreeLibrary(reader_);
        if(platform_)FreeLibrary(platform_);
    }
    HRESULT ensureStarted() {
        if(tried_)return status_;
        tried_=true;
        platform_=loadSystem(L"mfplat.dll");
        if(!platform_)return status_;
        reader_=loadSystem(L"mfreadwrite.dll");
        if(!reader_)return status_;
        if(!bind(platform_,"MFStartup",startup) ||
           !bind(platform_,"MFShutdown",shutdown) ||
           !bind(platform_,"MFCreateAttributes",createAttributes) ||
           !bind(platform_,"MFCreateMediaType",createMediaType) ||
           !bind(platform_,"MFCreateWaveFormatExFromMFMediaType",createWaveFormat) ||
           !bind(platform_,"MFGetStrideForBitmapInfoHeader",getStride) ||
           !bind(reader_,"MFCreateSourceReaderFromURL",createSourceReader)) {
            return status_=HRESULT_FROM_WIN32(ERROR_PROC_NOT_FOUND);
        }
        status_=startup(MF_VERSION,MFSTARTUP_FULL);
        started_=SUCCEEDED(status_);
        return status_;
    }
};

struct Frame {
    BITMAPINFO info{};
    std::vector<BYTE> pixels;
    Frame(UINT width,UINT height) {
        if(!width || !height || UINT64(width)*height>33554432) throw E_INVALIDARG;
        pixels.resize(width*height*4);
        auto& h=info.bmiHeader;
        h.biSize=sizeof(h); h.biWidth=width; h.biHeight=-LONG(height);
        h.biPlanes=1; h.biBitCount=32; h.biCompression=BI_RGB;
    }
};

std::shared_ptr<Frame> still(const wchar_t* path,bool ownedPng=false) {
    ComPtr<IWICImagingFactory> factory;
    check(CoCreateInstance(CLSID_WICImagingFactory1,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&factory)));
    ComPtr<IWICBitmapDecoder> decoder;
    if(FAILED(factory->CreateDecoderFromFilename(path,nullptr,GENERIC_READ,WICDecodeMetadataCacheOnDemand,&decoder)))return {};
    if(ownedPng){
        GUID type{};check(decoder->GetContainerFormat(&type));
        if(!IsEqualGUID(type,GUID_ContainerFormatPng))throw WINCODEC_ERR_UNKNOWNIMAGEFORMAT;
    }
    ComPtr<IWICBitmapFrameDecode> source;
    check(decoder->GetFrame(0,&source));
    ComPtr<IWICFormatConverter> converter;
    check(factory->CreateFormatConverter(&converter));
    check(converter->Initialize(source.Get(),GUID_WICPixelFormat32bppBGR,WICBitmapDitherTypeNone,nullptr,0,WICBitmapPaletteTypeCustom));
    UINT width,height;
    check(converter->GetSize(&width,&height));
    auto frame=std::make_shared<Frame>(width,height);
    check(converter->CopyPixels(nullptr,width*4,UINT(frame->pixels.size()),frame->pixels.data()));
    return frame;
}

struct Sound {
    HWAVEOUT device{};
    struct Slot {WAVEHDR header{};std::vector<BYTE> bytes;};
    std::array<Slot,8> slots;
    size_t index{};
    void open(MfRuntime& mf,IMFMediaType* type) {
        WAVEFORMATEX* format=nullptr;
        UINT size;
        check(mf.createWaveFormat(type,&format,&size,MFWaveFormatExConvertFlag_Normal));
        auto result=waveOutOpen(&device,WAVE_MAPPER,format,0,0,CALLBACK_NULL);
        CoTaskMemFree(format);
        if(result!=MMSYSERR_NOERROR)throw E_FAIL;
    }
    bool busy() const {
        for(auto& s:slots)if(s.header.dwFlags&WHDR_INQUEUE)return true;
        return false;
    }
    bool enqueue(BYTE* data,DWORD size) {
        auto& s=slots[index];
        auto& h=s.header;
        if(h.dwFlags&WHDR_INQUEUE)return false;
        if(h.dwFlags&WHDR_PREPARED)waveOutUnprepareHeader(device,&h,sizeof(h));
        s.bytes.assign(data,data+size);
        h={}; h.lpData=reinterpret_cast<char*>(s.bytes.data());h.dwBufferLength=size;
        if(waveOutPrepareHeader(device,&h,sizeof(h)) || waveOutWrite(device,&h,sizeof(h)))throw E_FAIL;
        index=(index+1)%slots.size();
        return true;
    }
    ~Sound() {
        if(!device)return;
        waveOutReset(device);
        for(auto& s:slots)if(s.header.dwFlags&WHDR_PREPARED)waveOutUnprepareHeader(device,&s.header,sizeof(WAVEHDR));
        waveOutClose(device);
    }
};

struct Locked {
    ComPtr<IMFMediaBuffer> buffer;
    BYTE* data{};
    DWORD length{};
    explicit Locked(IMFSample* sample){
        check(sample->ConvertToContiguousBuffer(&buffer));
        check(buffer->Lock(&data,nullptr,&length));
    }
    ~Locked(){buffer->Unlock();}
};

void copyVideo(MfRuntime& mf,IMFSample* sample, IMFMediaType* type, UINT width, UINT height, Frame& frame) {
    ComPtr<IMFMediaBuffer> buffer;
    check(sample->ConvertToContiguousBuffer(&buffer));
    const size_t row=static_cast<size_t>(width)*4;
    auto copyRows=[&](const BYTE* top, LONG stride) {
        const auto pitch=stride<0 ? -int64_t(stride) : int64_t(stride);
        if(!top || uint64_t(pitch)<row || uint64_t(pitch)*height>PTRDIFF_MAX)throw E_FAIL;
        for(UINT y=0;y<height;++y)
            std::memcpy(frame.pixels.data()+y*row,top+static_cast<ptrdiff_t>(stride)*y,row);
    };
    ComPtr<IMF2DBuffer> twoD;
    if(SUCCEEDED(buffer.As(&twoD))) {
        BYTE* top=nullptr;
        LONG stride=0;
        check(twoD->Lock2D(&top,&stride));
        try { copyRows(top,stride); }
        catch(...) { twoD->Unlock2D(); throw; }
        twoD->Unlock2D();
    } else {
        UINT32 rawStride=0;
        LONG stride=0;
        if(SUCCEEDED(type->GetUINT32(MF_MT_DEFAULT_STRIDE,&rawStride)))stride=static_cast<LONG>(rawStride);
        else check(mf.getStride(MFVideoFormat_RGB32.Data1,width,&stride));
        Locked data(sample);
        const auto pitch=stride<0 ? -int64_t(stride) : int64_t(stride);
        const auto last=uint64_t(pitch)*(height-1);
        if(uint64_t(pitch)<row || last+row>data.length)throw E_FAIL;
        copyRows(stride<0 ? data.data+last : data.data,stride);
    }
}
}
struct Player::Impl {
    std::mutex mutex;
    std::condition_variable cv;
    struct Request {std::wstring path;bool loop,poster; unsigned id; std::shared_ptr<const void> ownedPng;};
    Request current{};
    bool paused=false,quit=false;
    std::shared_ptr<Frame> frame;
    bool loaded=false, ended=false;
    HRESULT failure=S_OK;
    std::thread worker;
    Impl():worker([this]{run();}){}
    ~Impl() {
        {std::lock_guard<std::mutex> guard(mutex);quit=true;}
        cv.notify_all();
        worker.join();
    }
    void request(const std::wstring& path,bool loop,bool poster,std::shared_ptr<const void> ownedPng={}) {
        Request next{path,loop,poster,0,std::move(ownedPng)};
        std::shared_ptr<const void> previous;
        {
            std::lock_guard<std::mutex> guard(mutex);
            next.id=current.id+1;
            // No file lease destruction while holding the worker mutex.
            previous=std::move(current.ownedPng);
            current=std::move(next);
            frame.reset();
            failure=S_OK; loaded=false; ended=false; paused=false;
        }
        cv.notify_all();
    }
    void run() {
        HRESULT com=CoInitializeEx(nullptr,COINIT_MULTITHREADED);
        struct ComCleanup {
            HRESULT result;
            ~ComCleanup() { if(SUCCEEDED(result))CoUninitialize(); }
        } uninitialize{com};
        MfRuntime mf;
        unsigned id=0;
        for(;;) {
            std::unique_lock<std::mutex> lock(mutex);
            cv.wait(lock,[&]{return quit || id!=current.id;});
            if(quit)break;
            auto job=current;
            id=job.id;
            lock.unlock();
            if(job.path.empty())continue;
            HRESULT result=S_OK;
            try {
                check(com);
                const auto attributes=GetFileAttributesW(job.path.c_str());
                if(attributes==INVALID_FILE_ATTRIBUTES)throw HRESULT_FROM_WIN32(GetLastError());
                if(attributes&FILE_ATTRIBUTE_DIRECTORY)throw HRESULT_FROM_WIN32(ERROR_DIRECTORY);
                if(auto image=still(job.path.c_str(),static_cast<bool>(job.ownedPng)))publish(job,image);
                else if(job.ownedPng)throw WINCODEC_ERR_UNKNOWNIMAGEFORMAT;
                else {check(mf.ensureStarted());decode(mf,job);}
            } catch(HRESULT hr) {result=hr;} catch(...){result=E_FAIL;}
            lock.lock();
            if(current.id==id){
                if(FAILED(result)){failure=result;frame.reset();loaded=false;}
                else ended=loaded && !job.loop && !job.poster;
            }
            lock.unlock(); // The job's retained lease may remove scratch files on destruction.
        }
    }
    void publish(const Request& job,std::shared_ptr<Frame> next) {
        std::lock_guard<std::mutex> guard(mutex);
        if(current.id==job.id){frame=std::move(next);loaded=true;}
    }
    bool wait(const Request& job,Clock::time_point& start,LONGLONG timestamp,Sound& sound){
        std::unique_lock<std::mutex> lock(mutex);
        while(!quit && current.id==job.id) {
            if(paused){
                auto t=Clock::now();
                if(sound.device)waveOutPause(sound.device);
                cv.wait(lock,[&]{return quit || current.id!=job.id || !paused;});
                if(!quit && current.id==job.id && sound.device)waveOutRestart(sound.device);
                start+=Clock::now()-t;
                continue;
            }
            auto due=start+std::chrono::microseconds(timestamp/10);
            if(Clock::now()>=due)return true;
            cv.wait_until(lock,due);
        }
        return false;
    }
    void decode(MfRuntime& mf,const Request& job) {
        ComPtr<IMFAttributes> attributes;
        check(mf.createAttributes(&attributes,1));
        check(attributes->SetUINT32(MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING,TRUE));
        ComPtr<IMFSourceReader> reader;
        check(mf.createSourceReader(job.path.c_str(),attributes.Get(),&reader));
        check(reader->SetStreamSelection(static_cast<DWORD>(MF_SOURCE_READER_ALL_STREAMS),FALSE));
        auto select=[&](DWORD stream,const GUID& major,const GUID& subtype){
            ComPtr<IMFMediaType> native,type;
            if(FAILED(reader->GetNativeMediaType(stream,0,&native)))return type;
            check(reader->SetStreamSelection(stream,TRUE));
            check(mf.createMediaType(&type));
            check(type->SetGUID(MF_MT_MAJOR_TYPE,major));
            check(type->SetGUID(MF_MT_SUBTYPE,subtype));
            check(reader->SetCurrentMediaType(stream,nullptr,type.Get()));
            type.Reset();
            check(reader->GetCurrentMediaType(stream,&type));
            return type;
        };
        auto video=select(static_cast<DWORD>(MF_SOURCE_READER_FIRST_VIDEO_STREAM),MFMediaType_Video,MFVideoFormat_RGB32);
        Sound sound;
        if(!job.loop && !job.poster){
            auto audio=select(static_cast<DWORD>(MF_SOURCE_READER_FIRST_AUDIO_STREAM),MFMediaType_Audio,MFAudioFormat_PCM);
            if(audio)sound.open(mf,audio.Get());
        }
        if(job.poster && !video)throw HRESULT_FROM_WIN32(ERROR_NOT_SUPPORTED);
        if(!video && !sound.device)throw HRESULT_FROM_WIN32(ERROR_NOT_SUPPORTED);
        UINT width=0,height=0;
        if(video)check(MFGetAttributeSize(video.Get(),MF_MT_FRAME_SIZE,&width,&height));
        do {
            Clock::time_point start=Clock::now();
            bool first=true;
            int streams=int(video!=nullptr)+int(sound.device!=nullptr);
            while(streams && wait(job,start,0,sound)){
                DWORD index,flags;
                LONGLONG time;
                ComPtr<IMFSample> sample;
                check(reader->ReadSample(static_cast<DWORD>(MF_SOURCE_READER_ANY_STREAM),0,&index,&flags,&time,&sample));
                if(flags&MF_SOURCE_READERF_ERROR)throw E_FAIL;
                if(flags&MF_SOURCE_READERF_ENDOFSTREAM){--streams;continue;}
                if(!sample)continue;
                if(first){start=Clock::now()-std::chrono::microseconds(time/10);first=false;}
                if(!wait(job,start,time,sound))return;
                ComPtr<IMFMediaType> type;
                check(reader->GetCurrentMediaType(index,&type));
                GUID major;
                check(type->GetMajorType(&major));
                if(major==MFMediaType_Video){
                    check(MFGetAttributeSize(type.Get(),MF_MT_FRAME_SIZE,&width,&height));
                    auto next=std::make_shared<Frame>(width,height);
                    copyVideo(mf,sample.Get(),type.Get(),width,height,*next);
                    publish(job,next);
                    if(job.poster)return;
                }else if(sound.device){
                    Locked data(sample.Get());
                    if(!data.length)continue;
                    while(!sound.enqueue(data.data,data.length)){
                        if(!wait(job,start,0,sound))return;
                        Sleep(2);
                    }
                    if(!video)publish(job,{});
                }
            }
            if(!wait(job,start,0,sound))return;
            if(first)throw E_FAIL;
            if(!job.loop){
                while(sound.busy() && wait(job,start,0,sound))Sleep(2);
                return;
            }
            PROPVARIANT zero{};
            zero.vt=VT_I8;
            check(reader->SetCurrentPosition(GUID_NULL,zero));
        }while(true);
    }
};

Player::Player():state(std::make_unique<Impl>()){}
Player::~Player()=default;
void Player::play(const std::wstring& path,bool loop,std::shared_ptr<const void> owner){state->request(path,loop,false,std::move(owner));}
void Player::preview(const std::wstring& path,std::shared_ptr<const void> owner){state->request(path,false,true,std::move(owner));}
void Player::pause(bool paused){
    std::lock_guard<std::mutex> guard(state->mutex);
    state->paused=paused;state->cv.notify_all();
}
void Player::stop(){state->request({},false,false);}
bool Player::ready()const{std::lock_guard<std::mutex> guard(state->mutex);return state->loaded;}
bool Player::finished()const{std::lock_guard<std::mutex> guard(state->mutex);return state->ended;}
HRESULT Player::error()const{std::lock_guard<std::mutex> guard(state->mutex);return state->failure;}
void Player::draw(HDC target,RECT area){
    std::shared_ptr<Frame> f;
    {std::lock_guard<std::mutex> guard(state->mutex);f=state->frame;}
    if(!f || !target || area.right<=area.left || area.bottom<=area.top)return;
    StretchDIBits(target,area.left,area.top,area.right-area.left,area.bottom-area.top,
        0,0,f->info.bmiHeader.biWidth,-f->info.bmiHeader.biHeight,f->pixels.data(),&f->info,DIB_RGB_COLORS,SRCCOPY);
}
}
