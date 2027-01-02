//! HTTPS by Windows itself: its certificates, its proxy, no other library.

use std::ffi::c_void;
use std::time::{Duration, Instant};

use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

use super::Cancel;
use super::online::{Failed, Reply, Transport};

/// The most common name: it tells nothing about who asks.
const AGENT: PCWSTR = w!("Mozilla/5.0");
/// To resolve, connect, send and receive one part, each.
const PATIENCE_MS: i32 = 5_000;
/// For a whole answer that comes slowly.
const DEADLINE: Duration = Duration::from_secs(30);

pub struct WinHttp;

/// Closed when dropped.
struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> Result<Self, Failed> {
        if handle.is_null() {
            Err(Failed)
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is open and closed only here.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

impl Transport for WinHttp {
    fn get(&self, url: &str, limit: usize, cancel: &Cancel) -> Result<Reply, Failed> {
        let started = Instant::now();
        let rest = url.strip_prefix("https://").ok_or(Failed)?;
        let slash = rest.find('/').ok_or(Failed)?;
        let (host, path) = rest.split_at(slash);
        let (host, path) = (HSTRING::from(host), HSTRING::from(path));

        // SAFETY: the texts end with a zero and outlive the handles, which are
        // closed after their last use, the request first.
        unsafe {
            let session = Handle::new(WinHttpOpen(
                AGENT,
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            WinHttpSetTimeouts(
                session.0,
                PATIENCE_MS,
                PATIENCE_MS,
                PATIENCE_MS,
                PATIENCE_MS,
            )
            .map_err(|_| Failed)?;
            let connection = Handle::new(WinHttpConnect(session.0, &host, 443, 0))?;
            let request = Handle::new(WinHttpOpenRequest(
                connection.0,
                w!("GET"),
                &path,
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))?;
            let off = WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_REDIRECTS
                | WINHTTP_DISABLE_AUTHENTICATION;
            set(&request, WINHTTP_OPTION_DISABLE_FEATURE, off)?;
            // Never sends the Windows session's credentials.
            set(
                &request,
                WINHTTP_OPTION_AUTOLOGON_POLICY,
                WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH,
            )?;
            // Said no while the connection was being prepared.
            if cancel.is_cancelled() {
                return Err(Failed);
            }
            WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|_| Failed)?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|_| Failed)?;

            match status(&request)? {
                200 => {}
                301 | 302 | 303 | 307 | 308 => return Ok(Reply::Redirect(location(&request)?)),
                404 => return Ok(Reply::NotFound),
                _ => return Err(Failed),
            }
            let mut body = Vec::new();
            let mut part = vec![0u8; 64 * 1024];
            loop {
                if cancel.is_cancelled() || started.elapsed() > DEADLINE {
                    return Err(Failed);
                }
                let mut read = 0;
                WinHttpReadData(
                    request.0,
                    part.as_mut_ptr().cast(),
                    part.len() as u32,
                    &mut read,
                )
                .map_err(|_| Failed)?;
                if read == 0 {
                    return Ok(Reply::Body(body));
                }
                body.extend_from_slice(&part[..read as usize]);
                if body.len() > limit {
                    return Ok(Reply::TooLarge);
                }
            }
        }
    }
}

fn set(request: &Handle, option: u32, value: u32) -> Result<(), Failed> {
    // SAFETY: the request is open and the value is copied by the call.
    unsafe { WinHttpSetOption(Some(request.0), option, Some(&value.to_le_bytes())) }
        .map_err(|_| Failed)
}

fn status(request: &Handle) -> Result<u32, Failed> {
    let mut status = 0u32;
    let mut length = size_of::<u32>() as u32;
    // SAFETY: `length` is the size of `status`, which receives a number.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut length,
            std::ptr::null_mut(),
        )
    }
    .map_err(|_| Failed)?;
    Ok(status)
}

fn location(request: &Handle) -> Result<String, Failed> {
    let mut text = [0u16; 2048];
    let mut length = size_of_val(&text) as u32;
    // SAFETY: `length` is the size of `text` in bytes; a longer value fails.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_LOCATION,
            PCWSTR::null(),
            Some(text.as_mut_ptr().cast()),
            &mut length,
            std::ptr::null_mut(),
        )
    }
    .map_err(|_| Failed)?;
    // The length received leaves the closing zero out.
    String::from_utf16(&text[..length as usize / 2]).map_err(|_| Failed)
}
