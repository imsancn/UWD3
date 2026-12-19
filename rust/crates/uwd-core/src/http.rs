use std::ffi::c_void;
use std::ptr;

use crate::winutil::{last_error, os_error, wide};

type Hinternet = *mut c_void;

const WINHTTP_ACCESS_TYPE_DEFAULT_PROXY: u32 = 0;
const WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY: u32 = 4;
const WINHTTP_FLAG_SECURE: u32 = 0x0080_0000;
const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;
const MAX_DOWNLOAD: usize = 256 * 1024 * 1024;

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(
        psz_agent: *const u16,
        dw_access_type: u32,
        psz_proxy: *const u16,
        psz_proxy_bypass: *const u16,
        dw_flags: u32,
    ) -> Hinternet;
    fn WinHttpConnect(
        h_session: Hinternet,
        pswz_server_name: *const u16,
        n_server_port: u16,
        dw_reserved: u32,
    ) -> Hinternet;
    fn WinHttpOpenRequest(
        h_connect: Hinternet,
        pwsz_verb: *const u16,
        pwsz_object_name: *const u16,
        pwsz_version: *const u16,
        pwsz_referrer: *const u16,
        ppwsz_accept_types: *const *const u16,
        dw_flags: u32,
    ) -> Hinternet;
    fn WinHttpSendRequest(
        h_request: Hinternet,
        lpsz_headers: *const u16,
        dw_headers_length: u32,
        lp_optional: *const c_void,
        dw_optional_length: u32,
        dw_total_length: u32,
        dw_context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(h_request: Hinternet, lp_reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        h_request: Hinternet,
        dw_info_level: u32,
        pwsz_name: *const u16,
        lp_buffer: *mut c_void,
        lpdw_buffer_length: *mut u32,
        lpdw_index: *mut u32,
    ) -> i32;
    fn WinHttpQueryDataAvailable(h_request: Hinternet, lpdw_number_of_bytes_available: *mut u32)
        -> i32;
    fn WinHttpReadData(
        h_request: Hinternet,
        lp_buffer: *mut c_void,
        dw_number_of_bytes_to_read: u32,
        lpdw_number_of_bytes_read: *mut u32,
    ) -> i32;
    fn WinHttpSetTimeouts(
        h_internet: Hinternet,
        n_resolve_timeout: i32,
        n_connect_timeout: i32,
        n_send_timeout: i32,
        n_receive_timeout: i32,
    ) -> i32;
    fn WinHttpCloseHandle(h_internet: Hinternet) -> i32;
}

struct Handle(Hinternet);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn http_error(what: &str) -> String {
    let code = last_error();
    format!("{what} failed ({code}: {})", os_error(code))
}

/// Minimal HTTPS GET using the Windows WinHTTP stack: no TLS dependency and
/// works with the system proxy configuration.
pub fn get(url: &str) -> Result<Vec<u8>, String> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| format!("Unsupported URL: {url}"))?;
    let (host, path) = match rest.find('/') {
        Some(pos) => (&rest[..pos], &rest[pos..]),
        None => (rest, "/"),
    };
    let agent = wide("UWD3/2.0");
    let mut session = unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        )
    };
    if session.is_null() {
        session = unsafe {
            WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                ptr::null(),
                ptr::null(),
                0,
            )
        };
    }
    if session.is_null() {
        return Err(http_error("WinHttpOpen"));
    }
    let session = Handle(session);
    unsafe {
        WinHttpSetTimeouts(session.0, 15_000, 30_000, 30_000, 90_000);
    }

    let host_w = wide(host);
    let connect = unsafe { WinHttpConnect(session.0, host_w.as_ptr(), 443, 0) };
    if connect.is_null() {
        return Err(http_error("WinHttpConnect"));
    }
    let connect = Handle(connect);

    let verb = wide("GET");
    let path_w = wide(path);
    let request = unsafe {
        WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path_w.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    };
    if request.is_null() {
        return Err(http_error("WinHttpOpenRequest"));
    }
    let request = Handle(request);

    let headers = wide("Accept: */*\r\nUser-Agent: UWD3/2.0\r\n");
    let ok = unsafe {
        WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            u32::MAX,
            ptr::null(),
            0,
            0,
            0,
        )
    };
    if ok == 0 {
        return Err(http_error("WinHttpSendRequest"));
    }
    let ok = unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) };
    if ok == 0 {
        return Err(http_error("WinHttpReceiveResponse"));
    }

    let mut status: u32 = 0;
    let mut status_len = std::mem::size_of::<u32>() as u32;
    let ok = unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            &mut status as *mut u32 as *mut c_void,
            &mut status_len,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(http_error("WinHttpQueryHeaders"));
    }
    if status != 200 {
        return Err(format!("HTTP {status} for {url}"));
    }

    let mut data = Vec::new();
    loop {
        let mut available: u32 = 0;
        let ok = unsafe { WinHttpQueryDataAvailable(request.0, &mut available) };
        if ok == 0 {
            return Err(http_error("WinHttpQueryDataAvailable"));
        }
        if available == 0 {
            break;
        }
        let chunk = available.min(64 * 1024) as usize;
        if data.len() + chunk > MAX_DOWNLOAD {
            return Err(format!("Response too large for {url}"));
        }
        let start = data.len();
        data.resize(start + chunk, 0);
        let mut read: u32 = 0;
        let ok = unsafe {
            WinHttpReadData(
                request.0,
                data.as_mut_ptr().add(start) as *mut c_void,
                chunk as u32,
                &mut read,
            )
        };
        if ok == 0 {
            return Err(http_error("WinHttpReadData"));
        }
        data.truncate(start + read as usize);
        if read == 0 {
            break;
        }
    }
    Ok(data)
}
