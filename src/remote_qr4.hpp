#pragma once
#include <winsock2.h>
#include <windows.h>
#include <array>
#include <string_view>
#include <cstdint>

namespace abw::remote {
// Fixed version 4/L, byte mode, mask 0. 33x33, 80 data + 20 ECC codewords,
// one block, seven remainder bits. This is a bounded offline encoder for the
// short LAN URL only. Paint a four-module white quiet zone separately.
using RemoteQrMatrix=std::array<unsigned char,33*33>;
namespace qr4 {
inline unsigned char mul(unsigned char x,unsigned char y) noexcept {
    unsigned v=x,p=0;
    for(unsigned i=0;i<8;++i) {
        if(y&(1u<<i)) p^=v;
        v=(v<<1)^((v&0x80u)?0x11du:0u);
    }
    return static_cast<unsigned char>(p);
}
inline bool encode(std::string_view input,RemoteQrMatrix& result) noexcept {
    result.fill(0);
    if(input.empty()||input.size()>78) return false;
    for(const unsigned char c:input) if(c<0x21||c>0x7e) return false;
    std::array<unsigned char,100> bytes{};
    struct Clear { std::array<unsigned char,100>& b; ~Clear(){ SecureZeroMemory(b.data(),b.size()); } } clear{bytes};
    unsigned bits=0;
    const auto append=[&](unsigned value,unsigned width) {
        for(unsigned i=width;i>0;--i,++bits)
            bytes[bits/8]|=static_cast<unsigned char>(((value>>(i-1))&1u)<<(7-bits%8));
    };
    append(4,4); append(static_cast<unsigned>(input.size()),8);
    for(const unsigned char c:input) append(c,8);
    append(0,4);
    bits=(bits+7u)&~7u;
    for(unsigned n=bits/8, j=0;n<80;++n,++j) bytes[n]=(j%2)?0x11u:0xecu;

    std::array<unsigned char,21> g{}; g[0]=1;
    unsigned char root=1;
    for(unsigned n=0;n<20;++n) {
        for(unsigned i=n+1;i>0;--i) g[i]^=mul(g[i-1],root);
        root=mul(root,2);
    }
    for(unsigned n=0;n<80;++n) {
        const auto lead=static_cast<unsigned char>(bytes[n]^bytes[80]);
        for(unsigned i=80;i<99;++i) bytes[i]=static_cast<unsigned char>(bytes[i+1]^mul(g[i-79],lead));
        bytes[99]=mul(g[20],lead);
    }
    std::array<bool,33*33> function{};
    const auto set=[&](int x,int y,bool white_or_black) {
        if(x<0||x>=33||y<0||y>=33) return;
        const auto idx=static_cast<std::size_t>(33*y+x);
        function[idx]=true; result[idx]=static_cast<unsigned char>(white_or_black);
    };
    const auto magnitude=[](int n) { return n<0?-n:n; };
    const auto distance=[&](int x,int y) { const auto a=magnitude(x),b=magnitude(y); return a>b?a:b; };
    const auto finder=[&](int x,int y) {
        for(int j=-4;j<=4;++j) for(int i=-4;i<=4;++i) {
            const auto d=distance(i,j); set(x+i,y+j,d!=2&&d!=4);
        }
    };
    finder(3,3); finder(29,3); finder(3,29);
    for(int i=8;i<=24;++i) { set(6,i,i%2==0); set(i,6,i%2==0); }
    for(int j=-2;j<=2;++j) for(int i=-2;i<=2;++i) set(26+i,26+j,distance(i,j)!=1);
    const auto f=[](int i) { return (0x77c4u&(1u<<i))!=0; };
    for(int i=0;i<=5;++i) set(8,i,f(i));
    set(8,7,f(6)); set(8,8,f(7)); set(7,8,f(8));
    for(int i=9;i<15;++i) set(14-i,8,f(i));
    for(int i=0;i<=7;++i) set(32-i,8,f(i));
    for(int i=8;i<15;++i) set(8,18+i,f(i));
    set(8,25,true);

    unsigned cursor=0;
    bool up=true;
    for(int x=32;x>=1;x-=2) {
        if(x==6) x=5;
        for(int v=0;v<33;++v) {
            const int y=up?32-v:v;
            for(int j=0;j<2;++j) {
                const int xx=x-j;
                const auto index=static_cast<std::size_t>(33*y+xx);
                if(function[index]) continue;
                const bool data=cursor<800&&((bytes[cursor/8]>>(7-cursor%8))&1u)!=0;
                result[index]=static_cast<unsigned char>(data!=((xx+y)%2==0));
                ++cursor;
            }
        }
        up=!up;
    }
    if(cursor!=807) { result.fill(0); return false; }
    return true;
}
}

inline bool encode_remote_qr(std::string_view url,RemoteQrMatrix& matrix) noexcept {
    constexpr std::string_view prefix="http://";
    matrix.fill(0);
    if(url.substr(0,prefix.size())!=prefix||url.size()<prefix.size()+2+32) return false;
    const auto fragment=url.find("/#",prefix.size());
    if(fragment==std::string_view::npos || url.size()-fragment!=34) return false;
    // The session generated this exact LAN authority and random lowercase hex.
    // Reject arbitrary URL forms even when invoked separately from the panel.
    for(auto c:url.substr(prefix.size(),fragment-prefix.size()))
        if((c<'0'||c>'9')&&c!='.'&&c!=':') return false;
    for(auto c:url.substr(fragment+2))
        if((c<'0'||c>'9')&&(c<'a'||c>'f')) return false;
    return qr4::encode(url,matrix);
}
}

