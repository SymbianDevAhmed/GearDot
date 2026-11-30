//! RFCOMM transport for the Moto Buds battery reader.
use std::sync::OnceLock;
use windows::Win32::Devices::Bluetooth::{AF_BTH, BTHPROTO_RFCOMM, SOCKADDR_BTH};
use windows::Win32::Networking::WinSock::{
    SEND_RECV_FLAGS, SO_RCVTIMEO, SO_SNDTIMEO, SOCK_STREAM, SOCKET, SOL_SOCKET, WSADATA, WSAStartup, closesocket, connect, recv, send, setsockopt, socket,
};
use windows::core::GUID;

use crate::util::Deadline;

const SOCKET_MS: u32 = 4000;

/// A Winsock Bluetooth serial socket, closed on drop.
pub(super) struct Socket(SOCKET);

impl Drop for Socket {
    fn drop(&mut self) {
        unsafe { closesocket(self.0) };
    }
}

impl Socket {
    /// An RFCOMM connection to the service `service` of the device at `addr`.
    pub(super) fn connect(addr: u64, service: u128) -> Option<Self> {
        static STARTED: OnceLock<bool> = OnceLock::new();
        if !*STARTED.get_or_init(|| unsafe { WSAStartup(0x0202, &mut WSADATA::default()) } == 0) {
            return None;
        }
        let s = Socket(unsafe { socket(AF_BTH as i32, SOCK_STREAM, BTHPROTO_RFCOMM as i32) }.ok()?);
        s.timeout(SO_SNDTIMEO, SOCKET_MS);
        // Port 0: Windows looks the channel up in the device's service records by this id.
        let to = SOCKADDR_BTH { addressFamily: AF_BTH, btAddr: addr, serviceClassId: GUID::from_u128(service), port: 0 };
        let connected = unsafe { connect(s.0, (&raw const to).cast(), size_of::<SOCKADDR_BTH>() as i32) } == 0;
        connected.then_some(s)
    }

    fn timeout(&self, which: i32, ms: u32) {
        unsafe { setsockopt(self.0, SOL_SOCKET, which, Some(&ms.to_le_bytes())) };
    }

    pub(super) fn send(&self, data: &[u8]) -> bool {
        unsafe { send(self.0, data, SEND_RECV_FLAGS(0)) == data.len() as i32 }
    }

    /// The next bytes, waiting at most `ms`; None when the time is up or the link closed.
    pub(super) fn recv(&self, ms: u32) -> Option<Vec<u8>> {
        self.timeout(SO_RCVTIMEO, ms.max(1)); // 0 would wait for ever
        let mut chunk = [0u8; 512];
        let n = unsafe { recv(self.0, &mut chunk, SEND_RECV_FLAGS(0)) };
        (n > 0).then(|| chunk[..n as usize].to_vec())
    }

    /// Collects bytes for at most `ms`, until `parse` finds its answer in all that has arrived.
    pub(super) fn read_until<T>(&self, ms: u64, mut parse: impl FnMut(&[u8]) -> Option<T>) -> Option<T> {
        let end = Deadline::in_ms(ms);
        let mut got = Vec::new();
        while !end.passed() && got.len() < 8192 {
            got.extend(self.recv(end.left_ms())?);
            if let Some(v) = parse(&got) {
                return Some(v);
            }
        }
        None
    }
}
