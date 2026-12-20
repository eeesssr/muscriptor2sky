//! Query public releases on a background thread. Downloads stay in the browser.
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Networking::WinHttp::*,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::w,
};

const RELEASES: &str = "https://github.com/eeesssr/muscriptor2sky/releases";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
}

fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.split('.');
    let mut numbers = [0; 3];
    for n in &mut numbers {
        let part = parts.next()?;
        if !part.bytes().all(|b| b.is_ascii_digit()) || (part.len() > 1 && part.starts_with('0')) {
            return None;
        }
        *n = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

fn tag_version(tag: &str) -> Option<[u32; 3]> {
    version(
        tag.strip_prefix("desktop-v")
            .or_else(|| tag.strip_prefix('v'))?,
    )
}

fn newer(data: &[u8], current: &str) -> Result<Option<String>> {
    let installed = version(current).context("本机版本号无效")?;
    let releases: Vec<Release> =
        serde_json::from_slice(data).context("GitHub 返回的版本信息无效")?;
    Ok(releases
        .into_iter()
        .filter_map(|r| {
            if r.draft
                || r.prerelease
                || !r
                    .assets
                    .iter()
                    .any(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
            {
                return None;
            }
            let number = tag_version(&r.tag_name)?;
            (number > installed).then_some((number, r.tag_name))
        })
        .max_by_key(|r| r.0)
        .map(|r| r.1))
}

// Only build URLs for our repository, never open a URL from a JSON response.
fn release_url(tag: &str) -> String {
    if tag_version(tag).is_some() {
        format!("{RELEASES}/tag/{tag}")
    } else {
        RELEASES.into()
    }
}

pub fn open(tag: &str) -> Result<()> {
    let url: Vec<_> = release_url(tag).encode_utf16().chain([0]).collect();
    // SAFETY: all arguments are null or NUL-terminated UTF-16 for this synchronous call.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            url.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    ensure!(result as isize > 32, "无法打开浏览器，请检查默认浏览器设置");
    Ok(())
}

struct Handle(*mut c_void);
impl Handle {
    fn new(ptr: *mut c_void) -> Result<Self> {
        ensure!(!ptr.is_null(), "无法连接 GitHub，请检查网络");
        Ok(Self(ptr))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: each non-null WinHTTP handle has exactly one owner.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

pub fn check() -> Result<Option<String>> {
    fn ok(result: i32) -> Result<()> {
        ensure!(result != 0, "检查失败，请检查网络后重试");
        Ok(())
    }
    let mut body = Vec::new();
    // SAFETY: synchronous WinHTTP. Requests drop before the connection and session.
    // All strings are static UTF-16, write buffers are valid for their stated sizes.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("m2sky-desktop"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        ok(WinHttpSetTimeouts(session.0, 4000, 5000, 5000, 8000))?;
        let connection = Handle::new(WinHttpConnect(session.0, w!("api.github.com"), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            w!("/repos/eeesssr/muscriptor2sky/releases?per_page=100"),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        ok(WinHttpSendRequest(
            request.0,
            w!("Accept: application/vnd.github+json\r\n"),
            u32::MAX,
            null(),
            0,
            0,
            0,
        ))?;
        ok(WinHttpReceiveResponse(request.0, null_mut()))?;
        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        ok(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut size,
            null_mut(),
        ))?;
        match status {
            200 => (),
            403 | 429 => bail!("GitHub 暂时限制了请求，请稍后再试"),
            _ => bail!("GitHub 请求失败（HTTP {status}）"),
        }
        let mut buf = [0u8; 16384];
        loop {
            let mut count = 0;
            ok(WinHttpReadData(
                request.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut count,
            ))?;
            if count == 0 {
                break;
            }
            ensure!(
                body.len() + count as usize <= 4 * 1024 * 1024,
                "版本信息过大，请前往 Releases 查看"
            );
            body.extend_from_slice(&buf[..count as usize]);
        }
    }
    newer(&body, CURRENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn highest_stable_desktop_exe_wins() {
        let release = |tag: &str, draft: bool, pre: bool, file: &str| json!({"tag_name":tag, "draft":draft, "prerelease":pre,"assets":[{"name":file}]});
        let data = serde_json::to_vec(&[
            release("desktop-v2.1.0", true, false, "m2sky.exe"),
            release("desktop-v3.0.0", false, true, "m2sky.exe"),
            release("v2.2.0", false, false, "python.whl"),
            release("desktop-v2.0.20-rc.1", false, false, "m2sky.exe"),
            release("desktop-v2.0.10", false, false, "m2sky.exe"),
            release("desktop-v2.0.9", false, false, "m2sky.exe"),
        ])
        .unwrap();
        assert_eq!(
            newer(&data, "2.0.9").unwrap().as_deref(),
            Some("desktop-v2.0.10")
        );
        assert_eq!(newer(&data, "2.0.10").unwrap(), None);
        assert_eq!(newer(&data, "2.1.0").unwrap(), None);
        assert_eq!(newer(b"[]", CURRENT).unwrap(), None);
        assert!(newer(b"not JSON", CURRENT).is_err());
        assert_eq!(
            release_url("desktop-v2.0.10"),
            format!("{RELEASES}/tag/desktop-v2.0.10")
        );
        assert_eq!(release_url("v2.0.1/something"), RELEASES);
    }
    #[test]
    #[ignore = "accesses the public GitHub API"]
    fn live_release_check() {
        println!("GitHub check: {:?}", check().unwrap());
    }
}
