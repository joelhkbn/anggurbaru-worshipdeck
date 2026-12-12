use std::io;
use std::net::Ipv4Addr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotspot {
    pub ip: Ipv4Addr,
    mask: u32,
}

impl Hotspot {
    pub fn contains(self, ip: Ipv4Addr) -> bool {
        (u32::from(ip) & self.mask) == (u32::from(self.ip) & self.mask)
    }

    #[cfg(test)]
    pub fn loopback() -> Self {
        Self {
            ip: Ipv4Addr::LOCALHOST,
            mask: u32::MAX,
        }
    }
}

#[cfg(windows)]
pub fn detect() -> io::Result<Hotspot> {
    use windows::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
    use windows::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GET_ADAPTERS_ADDRESSES_FLAGS, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
    let mut bytes = 16_384u32;
    for _ in 0..3 {
        // The API writes linked structs into this buffer. Allocate with the
        // adapter type's alignment and keep it alive while traversing them.
        let mut data = vec![
            IP_ADAPTER_ADDRESSES_LH::default();
            (bytes as usize)
                .div_ceil(std::mem::size_of::<IP_ADAPTER_ADDRESSES_LH>())
        ];
        let root = data.as_mut_ptr();
        // AF_INET = IPv4. Skip anycast, multicast, DNS server lists.
        // SAFETY: the buffer is aligned and at least 'bytes' long.
        let status = unsafe {
            GetAdaptersAddresses(
                u32::from(AF_INET.0),
                GET_ADAPTERS_ADDRESSES_FLAGS(14),
                None,
                Some(root),
                &mut bytes,
            )
        };
        if status == ERROR_BUFFER_OVERFLOW.0 {
            continue;
        }
        if status != 0 {
            return Err(io::Error::other(
                "Adaptor Mobile Hotspot tidak bisa diperiksa.",
            ));
        }
        let mut matches = Vec::new();
        let mut ptr = root;
        // SAFETY: these lists and strings belong to the successful API result.
        unsafe {
            while let Some(adapter) = ptr.as_ref() {
                ptr = adapter.Next;
                if adapter.OperStatus != IfOperStatusUp || adapter.Description.0.is_null() {
                    continue;
                }
                let desc = adapter.Description.to_string().unwrap_or_default();
                if !desc
                    .to_ascii_lowercase()
                    .contains("microsoft wi-fi direct virtual adapter")
                {
                    continue;
                }
                let mut next = adapter.FirstUnicastAddress;
                while let Some(unicast) = next.as_ref() {
                    next = unicast.Next;
                    let addr = unicast.Address.lpSockaddr;
                    if addr.is_null()
                        || unicast.Address.iSockaddrLength
                            < std::mem::size_of::<SOCKADDR_IN>() as i32
                        || (*addr).sa_family != AF_INET
                    {
                        continue;
                    }
                    let ip = Ipv4Addr::from(
                        (*addr.cast::<SOCKADDR_IN>())
                            .sin_addr
                            .S_un
                            .S_addr
                            .to_ne_bytes(),
                    );
                    let prefix = unicast.OnLinkPrefixLength;
                    // Fail closed on alternate or uncertain network configurations.
                    if ip == Ipv4Addr::new(192, 168, 137, 1) && prefix == 24 {
                        matches.push(Hotspot {
                            ip,
                            mask: u32::MAX << (32 - prefix),
                        });
                    }
                }
            }
        }
        matches.sort_by_key(|h| (h.ip, h.mask));
        matches.dedup();
        return match matches.as_slice() {
            [hotspot] => Ok(*hotspot),
            [] => Err(io::Error::other(
                "Nyalakan Mobile Hotspot Windows, lalu coba lagi.",
            )),
            _ => Err(io::Error::other(
                "Hotspot tidak bisa dikenali dengan pasti. Remote tidak dibuka.",
            )),
        };
    }
    Err(io::Error::other(
        "Adaptor berubah saat diperiksa. Coba lagi.",
    ))
}

#[cfg(not(windows))]
pub fn detect() -> io::Result<Hotspot> {
    Err(io::Error::other("Mobile Hotspot memerlukan Windows."))
}
