//! Blocking HTTP for the downloads (card database, ratings, tags, EDHREC, card images).
//! Native builds use `ureq`. The web build (wasm32) can block only in a web worker (a
//! synchronous request, `webjobs`); on the page every request fails with a message and the
//! callers fall back as they do offline.

/// A failed request: the HTTP status if the server answered with one, and the message.
#[derive(Debug, Clone)]
pub struct NetError {
    pub status: Option<u16>,
    pub msg: String,
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.msg)
    }
}

/// GET `url` with `headers`, reading at most `limit` bytes of body.
pub fn get(url: &str, headers: &[(&str, &str)], limit: u64) -> Result<Vec<u8>, NetError> {
    imp::get(url, headers, limit)
}

/// POST `body` to `url` with `headers`, reading at most `limit` bytes of the answer.
pub fn post(
    url: &str,
    headers: &[(&str, &str)],
    body: &str,
    limit: u64,
) -> Result<Vec<u8>, NetError> {
    imp::post(url, headers, body, limit)
}

/// GET as text (the body must be UTF-8).
pub fn get_text(url: &str, headers: &[(&str, &str)], limit: u64) -> Result<String, NetError> {
    get(url, headers, limit).and_then(utf8)
}

/// POST, the answer as text.
pub fn post_text(
    url: &str,
    headers: &[(&str, &str)],
    body: &str,
    limit: u64,
) -> Result<String, NetError> {
    post(url, headers, body, limit).and_then(utf8)
}

fn utf8(b: Vec<u8>) -> Result<String, NetError> {
    String::from_utf8(b).map_err(|e| NetError {
        status: None,
        msg: e.to_string(),
    })
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::NetError;

    fn err(e: ureq::Error) -> NetError {
        let status = match e {
            ureq::Error::StatusCode(code) => Some(code),
            _ => None,
        };
        NetError {
            status,
            msg: e.to_string(),
        }
    }

    fn read(
        resp: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
        limit: u64,
    ) -> Result<Vec<u8>, NetError> {
        resp.map_err(err)?
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(err)
    }

    pub fn get(url: &str, headers: &[(&str, &str)], limit: u64) -> Result<Vec<u8>, NetError> {
        let mut req = ureq::get(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        read(req.call(), limit)
    }

    pub fn post(
        url: &str,
        headers: &[(&str, &str)],
        body: &str,
        limit: u64,
    ) -> Result<Vec<u8>, NetError> {
        let mut req = ureq::post(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        read(req.send(body), limit)
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::NetError;

    fn none() -> NetError {
        NetError {
            status: None,
            msg: "downloads are not available in the web version".into(),
        }
    }

    /// In a web worker a request may block: a synchronous XMLHttpRequest (CORS applies, so
    /// only sites that allow other pages, like Scryfall's API, answer). On the page itself,
    /// and outside the browser, there is no blocking network.
    #[cfg(target_os = "unknown")]
    pub fn get(url: &str, headers: &[(&str, &str)], limit: u64) -> Result<Vec<u8>, NetError> {
        use wasm_bindgen::JsCast;
        if js_sys::global()
            .dyn_into::<web_sys::DedicatedWorkerGlobalScope>()
            .is_err()
        {
            return Err(none());
        }
        let fail = |msg: &str| NetError {
            status: None,
            msg: msg.to_string(),
        };
        let xhr = web_sys::XmlHttpRequest::new().map_err(|_| fail("no XMLHttpRequest"))?;
        xhr.open_with_async("GET", url, false)
            .map_err(|_| fail("bad address"))?;
        // The browser sets User-Agent itself (a forbidden header); the rest are allowed.
        for (k, v) in headers {
            if !k.eq_ignore_ascii_case("user-agent") {
                let _ = xhr.set_request_header(k, v);
            }
        }
        xhr.set_response_type(web_sys::XmlHttpRequestResponseType::Arraybuffer);
        xhr.send()
            .map_err(|_| fail("request failed (offline, or the site doesn't allow web pages)"))?;
        let status = xhr.status().unwrap_or(0);
        if status == 0 {
            return Err(fail("request failed (offline, or the site doesn't allow web pages)"));
        }
        if !(200..300).contains(&status) {
            return Err(NetError {
                status: Some(status),
                msg: format!("HTTP {}", status),
            });
        }
        let body = xhr.response().map_err(|_| fail("no answer"))?;
        let bytes = js_sys::Uint8Array::new(&body).to_vec();
        if bytes.len() as u64 > limit {
            return Err(fail("answer too large"));
        }
        Ok(bytes)
    }

    #[cfg(not(target_os = "unknown"))]
    pub fn get(_: &str, _: &[(&str, &str)], _: u64) -> Result<Vec<u8>, NetError> {
        Err(none())
    }

    pub fn post(_: &str, _: &[(&str, &str)], _: &str, _: u64) -> Result<Vec<u8>, NetError> {
        Err(none())
    }
}
