//! Blocking HTTP for the downloads (card database, ratings, tags, EDHREC, card images).
//! Native builds use `ureq`; the web build (wasm32) has no blocking network, so every
//! request there fails with a message and the callers fall back as they do offline.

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

    pub fn get(_: &str, _: &[(&str, &str)], _: u64) -> Result<Vec<u8>, NetError> {
        Err(none())
    }

    pub fn post(_: &str, _: &[(&str, &str)], _: &str, _: u64) -> Result<Vec<u8>, NetError> {
        Err(none())
    }
}
