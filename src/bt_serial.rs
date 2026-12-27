//! Bounded RFCOMM transport for already connected Bluetooth devices.
use std::{
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::OnceLock,
    time::{Duration, Instant},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::Bluetooth::{AF_BTH, BTHPROTO_RFCOMM, SOCKADDR_BTH},
        Foundation::{CloseHandle, HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0},
        Networking::WinSock::*,
        System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject},
    },
};

pub(crate) const SERIAL_PORT: u128 = 0x00001101_0000_1000_8000_00805f9b34fb;

/// One process' turn to connect to a pair of earbuds. They take one serial connection at a time,
/// while GearDot reads the battery, reads the noise mode and sets it from separate processes.
pub(crate) struct Turn {
    mutex: HANDLE,
    held: bool,
}

impl Turn {
    /// Waits up to `limit` for another process to finish, then goes ahead in any case.
    pub(crate) fn wait(address: u64, limit: Duration) -> Self {
        let name: Vec<u16> = format!("Local\\GearDot.Earbuds.{address:012x}\0")
            .encode_utf16()
            .collect();
        unsafe {
            let mutex = CreateMutexW(null(), 0, name.as_ptr());
            // A process that ended during its turn leaves the mutex abandoned, which is as good.
            let held = !mutex.is_null()
                && matches!(
                    WaitForSingleObject(mutex, limit.as_millis() as u32),
                    WAIT_OBJECT_0 | WAIT_ABANDONED
                );
            Self { mutex, held }
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        unsafe {
            if self.held {
                ReleaseMutex(self.mutex);
            }
            if !self.mutex.is_null() {
                CloseHandle(self.mutex);
            }
        }
    }
}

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
        Self::connect(address, service, channel, Duration::from_secs(2)).ok()
    }

    /// Opens a connection within `limit`, or returns the Windows error code.
    pub(crate) fn connect(
        address: u64,
        service: u128,
        channel: Option<u32>,
        limit: Duration,
    ) -> Result<Self, i32> {
        static STARTED: OnceLock<bool> = OnceLock::new();
        if !*STARTED.get_or_init(|| unsafe { WSAStartup(0x0202, &mut zeroed()) == 0 }) {
            return Err(WSANOTINITIALISED);
        }
        unsafe {
            let handle = socket(i32::from(AF_BTH), SOCK_STREAM, BTHPROTO_RFCOMM as i32);
            if handle == INVALID_SOCKET {
                return Err(WSAGetLastError());
            }
            let socket = Self(handle);
            if ioctlsocket(handle, FIONBIO, &mut 1) != 0 {
                return Err(WSAGetLastError());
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
                let error = WSAGetLastError();
                if error != WSAEWOULDBLOCK {
                    return Err(error);
                }
                let mut writable: FD_SET = zeroed();
                writable.fd_count = 1;
                writable.fd_array[0] = handle;
                let mut failed = writable;
                let limit = TIMEVAL {
                    tv_sec: limit.as_secs() as i32,
                    tv_usec: limit.subsec_micros() as i32,
                };
                match select(0, null_mut(), &mut writable, &mut failed, &limit) {
                    0 => return Err(WSAETIMEDOUT),
                    SOCKET_ERROR => return Err(WSAGetLastError()),
                    _ => {}
                }
                if writable.fd_count == 0 || failed.fd_count != 0 {
                    return Err(socket.last_error());
                }
            }
            if ioctlsocket(handle, FIONBIO, &mut 0) != 0 {
                return Err(WSAGetLastError());
            }
            Ok(socket)
        }
    }

    /// Why the connection could not be opened.
    fn last_error(&self) -> i32 {
        let mut error = 0i32;
        let mut length = size_of::<i32>() as i32;
        unsafe {
            getsockopt(
                self.0,
                SOL_SOCKET,
                SO_ERROR,
                (&raw mut error).cast(),
                &mut length,
            );
        }
        error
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
        parse: impl FnMut(&[u8]) -> Option<T>,
    ) -> Option<T> {
        self.write(query)
            .then(|| self.listen(Duration::from_millis(1700), parse))
            .flatten()
    }

    /// Reads until `parse` finds what it looks for in everything received so far.
    pub(crate) fn listen<T>(
        &self,
        limit: Duration,
        mut parse: impl FnMut(&[u8]) -> Option<T>,
    ) -> Option<T> {
        let deadline = Instant::now() + limit;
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
