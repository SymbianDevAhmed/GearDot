//! Bounded RFCOMM transport for already connected Bluetooth devices.
use std::{
    mem::{size_of, zeroed},
    ptr::null_mut,
    sync::OnceLock,
    time::{Duration, Instant},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::Bluetooth::{AF_BTH, BTHPROTO_RFCOMM, SOCKADDR_BTH},
        Networking::WinSock::*,
    },
};

pub(crate) const SERIAL_PORT: u128 = 0x00001101_0000_1000_8000_00805f9b34fb;

pub(crate) struct Socket(SOCKET);

impl Drop for Socket {
    fn drop(&mut self) {
        unsafe {
            closesocket(self.0);
        }
    }
}

impl Socket {
    pub(crate) fn open(address: u64, service: u128, channel: Option<u32>) -> Option<Self> {
        static STARTED: OnceLock<bool> = OnceLock::new();
        if !*STARTED.get_or_init(|| unsafe { WSAStartup(0x0202, &mut zeroed()) == 0 }) {
            return None;
        }
        unsafe {
            let handle = socket(i32::from(AF_BTH), SOCK_STREAM, BTHPROTO_RFCOMM as i32);
            if handle == INVALID_SOCKET {
                return None;
            }
            let socket = Self(handle);
            if ioctlsocket(handle, FIONBIO, &mut 1) != 0 {
                return None;
            }
            let target = SOCKADDR_BTH {
                addressFamily: AF_BTH,
                btAddr: address,
                serviceClassId: GUID::from_u128(if channel.is_some() { 0 } else { service }),
                port: channel.unwrap_or(0),
            };
            if connect(
                handle,
                (&raw const target).cast(),
                size_of::<SOCKADDR_BTH>() as i32,
            ) != 0
            {
                if WSAGetLastError() != WSAEWOULDBLOCK {
                    return None;
                }
                let mut writable: FD_SET = zeroed();
                writable.fd_count = 1;
                writable.fd_array[0] = handle;
                let mut failed = writable;
                let limit = TIMEVAL {
                    tv_sec: 2,
                    tv_usec: 0,
                };
                if select(0, null_mut(), &mut writable, &mut failed, &limit) <= 0
                    || writable.fd_count == 0
                    || failed.fd_count != 0
                {
                    return None;
                }
            }
            if ioctlsocket(handle, FIONBIO, &mut 0) != 0 {
                return None;
            }
            Some(socket)
        }
    }

    fn timeout(&self, option: i32, millis: u32) {
        let value = millis.max(1).to_ne_bytes();
        unsafe {
            setsockopt(
                self.0,
                SOL_SOCKET,
                option,
                value.as_ptr(),
                value.len() as i32,
            );
        }
    }

    pub(crate) fn write(&self, query: &[u8]) -> bool {
        self.timeout(SO_SNDTIMEO, 1000);
        (unsafe { send(self.0, query.as_ptr(), query.len() as i32, 0) }) == query.len() as i32
    }

    pub(crate) fn exchange<T>(
        &self,
        query: &[u8],
        mut parse: impl FnMut(&[u8]) -> Option<T>,
    ) -> Option<T> {
        if !self.write(query) {
            return None;
        }
        let deadline = Instant::now() + Duration::from_millis(1700);
        let mut stream = Vec::with_capacity(512);
        let mut buffer = [0u8; 512];
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            if stream.len() >= 4096 {
                break;
            }
            self.timeout(SO_RCVTIMEO, remaining.as_millis() as u32);
            let count = unsafe { recv(self.0, buffer.as_mut_ptr(), buffer.len() as i32, 0) };
            if count <= 0 {
                break;
            }
            stream.extend_from_slice(&buffer[..count as usize]);
            if let Some(report) = parse(&stream) {
                return Some(report);
            }
        }
        None
    }
}
